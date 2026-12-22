//! Windows named-pipe security (spec I, shared RDP/Citrix machines).
//!
//! The pipe name holds the user name, so another user on the same machine
//! could guess it. Each pipe instance is therefore created with a DACL that
//! grants only the current user's SID (`D:P(A;;GA;;;<SID>)`, no Everyone,
//! no SYSTEM: the only client is this user's browser-started host, and
//! SYSTEM or an administrator can read any process anyway). The app checks
//! that each client process runs as the same user, and the host checks the
//! server process before it sends anything.
//!
//! The same user-only DACL protects the MCP folder and its files
//! ([`create_private_dir`], [`create_private_file`]; spec-mcp.md L-E2 BL-2).
//!
//! Declared with `extern "system"`: no new crate (like `verify.rs` and
//! `hotkeys.rs` in the desktop crate).
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{FromRawHandle, RawHandle};
use std::path::Path;
use std::ptr::null_mut;

use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};

type Handle = *mut c_void;

#[repr(C)]
struct SecurityAttributes {
    n_length: u32,
    security_descriptor: *mut c_void,
    inherit_handle: i32,
}

// FFI layouts: some fields are only there for the size and offsets.
#[allow(dead_code)]
#[repr(C)]
struct Acl {
    revision: u8,
    sbz1: u8,
    size: u16,
    ace_count: u16,
    sbz2: u16,
}

#[allow(dead_code)]
#[repr(C)]
struct AceHeader {
    ace_type: u8,
    flags: u8,
    size: u16,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> Handle;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
    fn CloseHandle(h: Handle) -> i32;
    fn LocalFree(mem: *mut c_void) -> *mut c_void;
    fn GetNamedPipeClientProcessId(pipe: Handle, pid: *mut u32) -> i32;
    fn GetNamedPipeServerProcessId(pipe: Handle, pid: *mut u32) -> i32;
    fn CreateDirectoryW(path: *const u16, sa: *mut SecurityAttributes) -> i32;
    fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        sa: *mut SecurityAttributes,
        disposition: u32,
        flags: u32,
        template: Handle,
    ) -> Handle;
}

#[link(name = "advapi32")]
extern "system" {
    fn OpenProcessToken(process: Handle, access: u32, token: *mut Handle) -> i32;
    fn GetTokenInformation(token: Handle, class: i32, info: *mut c_void, len: u32, ret: *mut u32) -> i32;
    fn GetLengthSid(sid: *mut c_void) -> u32;
    fn IsValidSid(sid: *mut c_void) -> i32;
    fn ConvertSidToStringSidW(sid: *mut c_void, out: *mut *mut u16) -> i32;
    fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
        sddl: *const u16,
        revision: u32,
        sd: *mut *mut c_void,
        size: *mut u32,
    ) -> i32;
    fn GetSecurityInfo(
        handle: Handle,
        object_type: i32,
        info: u32,
        owner: *mut *mut c_void,
        group: *mut *mut c_void,
        dacl: *mut *mut Acl,
        sacl: *mut *mut c_void,
        sd: *mut *mut c_void,
    ) -> u32;
    fn GetAce(acl: *const Acl, index: u32, ace: *mut *mut c_void) -> i32;
    fn GetSecurityDescriptorDacl(sd: *mut c_void, present: *mut i32, dacl: *mut *mut Acl, defaulted: *mut i32) -> i32;
    fn SetNamedSecurityInfoW(
        name: *mut u16,
        object_type: i32,
        info: u32,
        owner: *mut c_void,
        group: *mut c_void,
        dacl: *mut Acl,
        sacl: *mut Acl,
    ) -> u32;
}

const TOKEN_QUERY: u32 = 0x0008;
const TOKEN_USER_CLASS: i32 = 1;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const SDDL_REVISION_1: u32 = 1;
const SE_FILE_OBJECT: i32 = 1;
const SE_KERNEL_OBJECT: i32 = 6;
const DACL_SECURITY_INFORMATION: u32 = 4;
const PROTECTED_DACL_SECURITY_INFORMATION: u32 = 0x8000_0000;
const GENERIC_READ: u32 = 0x8000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;
const CREATE_NEW: u32 = 1;
const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const ERROR_ALREADY_EXISTS: i32 = 183;
/// `ACCESS_ALLOWED_ACE`: header (4 bytes), mask (4 bytes), then the SID.
const ALLOWED_ACE_SID_OFFSET: usize = 8;

/// Closes a handle when dropped.
struct Owned(Handle);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: the handle was opened by this module and is closed once.
        unsafe { CloseHandle(self.0) };
    }
}

/// Frees `LocalAlloc` memory the system handed back when dropped.
struct Local(*mut c_void);

impl Drop for Local {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: the pointer came from a Win32 call that says to LocalFree it.
            unsafe { LocalFree(self.0) };
        }
    }
}

/// The user SID (bytes) of the process behind `process`.
fn process_sid(process: Handle) -> io::Result<Vec<u8>> {
    let mut token: Handle = null_mut();
    // SAFETY: `process` is a valid process handle; `token` receives a new handle.
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let token = Owned(token);
    let mut len = 0u32;
    // SAFETY: size query with a null buffer; fails with ERROR_INSUFFICIENT_BUFFER and sets `len`.
    unsafe { GetTokenInformation(token.0, TOKEN_USER_CLASS, null_mut(), 0, &mut len) };
    if len == 0 {
        return Err(io::Error::last_os_error());
    }
    // u64 elements keep TOKEN_USER's pointer field aligned.
    let mut buf = vec![0u64; (len as usize).div_ceil(8)];
    // SAFETY: `buf` holds at least `len` bytes.
    if unsafe { GetTokenInformation(token.0, TOKEN_USER_CLASS, buf.as_mut_ptr().cast(), len, &mut len) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // TOKEN_USER starts with SID_AND_ATTRIBUTES, whose first field is the SID pointer
    // (it points into `buf`, which is still alive).
    // SAFETY: `buf` is 8-byte aligned and starts with that pointer.
    let sid = unsafe { std::ptr::read(buf.as_ptr().cast::<*mut c_void>()) };
    sid_bytes(sid)
}

/// A copy of the SID at `sid`.
fn sid_bytes(sid: *mut c_void) -> io::Result<Vec<u8>> {
    // SAFETY: `sid` points at memory the system filled in; IsValidSid checks it first.
    unsafe {
        if sid.is_null() || IsValidSid(sid) == 0 {
            return Err(io::Error::other("invalid SID"));
        }
        let n = GetLengthSid(sid) as usize;
        Ok(std::slice::from_raw_parts(sid.cast::<u8>(), n).to_vec())
    }
}

/// The SID at `sid` as text (`S-1-5-21-…`).
fn sid_string(sid: *mut c_void) -> io::Result<String> {
    let mut out: *mut u16 = null_mut();
    // SAFETY: `sid` is a valid SID; `out` receives a LocalAlloc'd, NUL-ended string.
    if unsafe { ConvertSidToStringSidW(sid, &mut out) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let _free = Local(out.cast());
    let mut n = 0;
    // SAFETY: the string ends with a NUL.
    unsafe {
        while *out.add(n) != 0 {
            n += 1;
        }
        Ok(String::from_utf16_lossy(std::slice::from_raw_parts(out, n)))
    }
}

/// The current user's SID as text.
pub fn current_user_sid() -> io::Result<String> {
    // SAFETY: GetCurrentProcess returns a pseudo handle that needs no closing.
    let mut sid = process_sid(unsafe { GetCurrentProcess() })?;
    sid_string(sid.as_mut_ptr().cast())
}

/// The user SID of the process `pid`.
fn pid_sid(pid: u32) -> io::Result<Vec<u8>> {
    // SAFETY: plain call; a null result is an error.
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if h.is_null() {
        return Err(io::Error::last_os_error());
    }
    let h = Owned(h);
    process_sid(h.0)
}

fn my_sid() -> io::Result<Vec<u8>> {
    // SAFETY: pseudo handle of this process.
    process_sid(unsafe { GetCurrentProcess() })
}

/// A security descriptor whose DACL grants only the current user
/// (`D:P(A;;GA;;;<SID>)`; with `inherit`, `D:P(A;OICI;FA;;;<SID>)` so new
/// files and folders inside get the same). An inheritable ACE names the
/// specific `FA` (FILE_ALL_ACCESS, what GA maps to for files): with the
/// generic GA, Windows splits it into two ACEs (an effective one and an
/// inherit-only one) when it sets the DACL on an existing folder.
fn user_only_sd(inherit: bool) -> io::Result<Local> {
    let (flags, rights) = if inherit { ("OICI", "FA") } else { ("", "GA") };
    let sddl: Vec<u16> = format!("D:P(A;{flags};{rights};;;{})", current_user_sid()?)
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let mut sd: *mut c_void = null_mut();
    // SAFETY: `sddl` is NUL-ended; `sd` receives a LocalAlloc'd descriptor.
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), SDDL_REVISION_1, &mut sd, null_mut())
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(Local(sd))
}

fn attributes(sd: &Local) -> SecurityAttributes {
    SecurityAttributes {
        n_length: std::mem::size_of::<SecurityAttributes>() as u32,
        security_descriptor: sd.0,
        inherit_handle: 0,
    }
}

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}

/// Create a pipe instance that only the current user can open.
pub fn create_server(opts: &ServerOptions, name: &str) -> io::Result<NamedPipeServer> {
    let sd = user_only_sd(false)?;
    let mut sa = attributes(&sd);
    // SAFETY: `sa` is a valid SECURITY_ATTRIBUTES that outlives the call.
    unsafe { opts.create_with_security_attributes_raw(name, (&mut sa as *mut SecurityAttributes).cast()) }
}

/// Create the folder `path` with a protected DACL that grants only the
/// current user (inherited by what is created inside). An existing plain
/// folder gets that DACL; a file or link in its place is refused.
pub fn create_private_dir(path: &Path) -> io::Result<()> {
    let sd = user_only_sd(true)?;
    let mut sa = attributes(&sd);
    let mut name = wide(path);
    // SAFETY: `name` is NUL-ended; `sa` outlives the call.
    if unsafe { CreateDirectoryW(name.as_ptr(), &mut sa) } != 0 {
        return Ok(());
    }
    let err = io::Error::last_os_error();
    if err.raw_os_error() != Some(ERROR_ALREADY_EXISTS) {
        return Err(err);
    }
    let m = std::fs::symlink_metadata(path)?;
    if !m.is_dir() || m.file_type().is_symlink() {
        return Err(io::Error::other("not a plain folder"));
    }
    let (mut present, mut defaulted) = (0i32, 0i32);
    let mut dacl: *mut Acl = null_mut();
    // SAFETY: `sd` is a valid descriptor; `dacl` points into it while `sd` lives.
    if unsafe { GetSecurityDescriptorDacl(sd.0, &mut present, &mut dacl, &mut defaulted) } == 0 || present == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `name` is NUL-ended; `dacl` is valid; only the DACL is set, protected
    // from inheriting the parent's entries.
    let rc = unsafe {
        SetNamedSecurityInfoW(
            name.as_mut_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            dacl,
            null_mut(),
        )
    };
    if rc != 0 {
        return Err(io::Error::from_raw_os_error(rc as i32));
    }
    Ok(())
}

/// Create a new file at `path`, open for reading and writing, with a
/// protected DACL that grants only the current user. Fails if anything is
/// already there.
pub fn create_private_file(path: &Path) -> io::Result<std::fs::File> {
    let sd = user_only_sd(false)?;
    let mut sa = attributes(&sd);
    let name = wide(path);
    // SAFETY: `name` is NUL-ended; `sa` outlives the call; CREATE_NEW never
    // opens an existing file or link.
    let h = unsafe {
        CreateFileW(
            name.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            0,
            &mut sa,
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            null_mut(),
        )
    };
    if h as isize == -1 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `h` is a new, valid file handle that the File now owns.
    Ok(unsafe { std::fs::File::from_raw_handle(h) })
}

/// Does the process at the other end of the server pipe `pipe` run as us?
pub fn client_is_current_user(pipe: RawHandle) -> io::Result<bool> {
    let mut pid = 0u32;
    // SAFETY: `pipe` is a connected server pipe handle.
    if unsafe { GetNamedPipeClientProcessId(pipe.cast(), &mut pid) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(pid_sid(pid)? == my_sid()?)
}

/// Does the process that serves the client pipe `pipe` run as us?
pub fn server_is_current_user(pipe: RawHandle) -> io::Result<bool> {
    let mut pid = 0u32;
    // SAFETY: `pipe` is an open client pipe handle.
    if unsafe { GetNamedPipeServerProcessId(pipe.cast(), &mut pid) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(pid_sid(pid)? == my_sid()?)
}

/// The DACL of a kernel object: (ACE type, SID as text) for each entry.
/// For tests and diagnostics.
pub fn dacl_entries(handle: RawHandle) -> io::Result<Vec<(u8, String)>> {
    object_dacl_entries(handle, SE_KERNEL_OBJECT)
}

/// The DACL of the file or folder `path`, as [`dacl_entries`].
pub fn path_dacl_entries(path: &Path) -> io::Result<Vec<(u8, String)>> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    let f = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)?;
    object_dacl_entries(f.as_raw_handle(), SE_FILE_OBJECT)
}

fn object_dacl_entries(handle: RawHandle, object_type: i32) -> io::Result<Vec<(u8, String)>> {
    let mut dacl: *mut Acl = null_mut();
    let mut sd: *mut c_void = null_mut();
    // SAFETY: `handle` is open with READ_CONTROL; `sd` is LocalFree'd below,
    // and `dacl` points into it.
    let rc = unsafe {
        GetSecurityInfo(
            handle.cast(),
            object_type,
            DACL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            &mut dacl,
            null_mut(),
            &mut sd,
        )
    };
    if rc != 0 {
        return Err(io::Error::from_raw_os_error(rc as i32));
    }
    let _free = Local(sd);
    if dacl.is_null() {
        return Err(io::Error::other("no DACL: everyone has access"));
    }
    // SAFETY: `dacl` is a valid ACL inside `sd`.
    let count = unsafe { (*dacl).ace_count };
    let mut out = Vec::new();
    for i in 0..u32::from(count) {
        let mut ace: *mut c_void = null_mut();
        // SAFETY: `i` is below the ACE count.
        if unsafe { GetAce(dacl, i, &mut ace) } == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: every ACE starts with an ACE_HEADER.
        let header = unsafe { std::ptr::read_unaligned(ace.cast::<AceHeader>()) };
        let sid = if usize::from(header.size) > ALLOWED_ACE_SID_OFFSET && header.ace_type <= 1 {
            // ACCESS_ALLOWED (0) and ACCESS_DENIED (1) ACEs keep the SID at offset 8.
            // SAFETY: the ACE is `header.size` bytes long.
            sid_string(unsafe { ace.cast::<u8>().add(ALLOWED_ACE_SID_OFFSET) }.cast())?
        } else {
            String::new()
        };
        out.push((header.ace_type, sid));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::io::AsRawHandle;
    use tokio::net::windows::named_pipe::ClientOptions;

    fn name(tag: &str) -> String {
        format!(r"\\.\pipe\testmate-winsec-{tag}-{}", std::process::id())
    }

    /// ★ The app's pipe has exactly one ACE: allow, the current user's SID.
    /// A pipe made the old way (`ServerOptions::create`, default security)
    /// lists more (SYSTEM, Administrators, Everyone read), so this fails there.
    #[tokio::test]
    async fn pipe_dacl_grants_only_the_current_user() {
        let me = current_user_sid().unwrap();
        assert!(me.starts_with("S-1-5-"), "{me}");
        let n = name("dacl");
        let server = create_server(
            ServerOptions::new()
                .first_pipe_instance(true)
                .reject_remote_clients(true),
            &n,
        )
        .unwrap();
        let entries = dacl_entries(server.as_raw_handle()).unwrap();
        assert_eq!(entries, vec![(0u8, me.clone())]);

        let old = ServerOptions::new()
            .first_pipe_instance(true)
            .create(name("old"))
            .unwrap();
        let old_entries = dacl_entries(old.as_raw_handle()).unwrap();
        assert!(old_entries.len() > 1, "default security is wider: {old_entries:?}");

        // Both ends see the same user at the other end.
        let client = ClientOptions::new().open(&n).unwrap();
        server.connect().await.unwrap();
        assert!(client_is_current_user(server.as_raw_handle()).unwrap());
        assert!(server_is_current_user(client.as_raw_handle()).unwrap());
    }

    /// The MCP folder and secret file grant only the current user, from
    /// creation; an older folder with inherited entries is narrowed.
    #[test]
    fn mcp_secret_dacl_readback() {
        let me = current_user_sid().unwrap();
        let base = std::env::temp_dir().join(format!("tmnm-dacl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let dir = base.join("mcp");
        create_private_dir(&dir).unwrap();
        assert_eq!(path_dacl_entries(&dir).unwrap(), vec![(0u8, me.clone())]);
        let secret = dir.join("secret");
        let mut f = create_private_file(&secret).unwrap();
        std::io::Write::write_all(&mut f, b"k").unwrap();
        drop(f);
        assert_eq!(path_dacl_entries(&secret).unwrap(), vec![(0u8, me.clone())]);
        assert!(create_private_file(&secret).is_err(), "never reuses a file");

        let old = base.join("old");
        std::fs::create_dir(&old).unwrap();
        assert!(path_dacl_entries(&old).unwrap().len() > 1, "inherited entries");
        create_private_dir(&old).unwrap();
        assert_eq!(path_dacl_entries(&old).unwrap(), vec![(0u8, me)]);
        let _ = std::fs::remove_dir_all(&base);
    }
}
