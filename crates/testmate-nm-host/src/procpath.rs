//! Process and user facts for the MCP peer check (spec-mcp.md L-E3 §2,
//! "Child peer check"), plus the macOS per-user temp folder.
//!
//! Before the `--mcp` child sends anything, it checks that the process
//! serving the socket or pipe runs this same executable as this same user:
//! - macOS/Linux: the peer's uid and pid from the socket (`getpeereid` /
//!   `LOCAL_PEEREPID`, `SO_PEERCRED`, through tokio), the pid's executable
//!   (`proc_pidpath`, `/proc/<pid>/exe`), `realpath`, compared with the
//!   canonical `current_exe()`;
//! - Windows: `GetNamedPipeServerProcessId` → `QueryFullProcessImageNameW`
//!   → canonical path (`GetFinalPathNameByHandleW`, through
//!   `std::fs::canonicalize`), compared case-insensitively, plus
//!   `winsec::server_is_current_user`.
//!
//! Hand-written `extern` declarations, no new crate (like `winsec.rs`).
#![allow(unsafe_code)]

use std::io;
use std::path::{Path, PathBuf};

/// The canonical path of this process's executable.
pub fn current_exe_canonical() -> io::Result<PathBuf> {
    std::fs::canonicalize(std::env::current_exe()?)
}

/// Whether two canonical executable paths name the same file: exact on
/// Unix, case-insensitive on Windows.
pub fn same_exe(a: &Path, b: &Path) -> bool {
    if cfg!(windows) {
        a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
    } else {
        a == b
    }
}

// ------------------------------------------------------------------ Unix

#[cfg(unix)]
extern "C" {
    fn getuid() -> u32;
}

/// The real user id of this process.
#[cfg(unix)]
pub fn current_uid() -> u32 {
    // SAFETY: getuid has no preconditions and cannot fail.
    unsafe { getuid() }
}

/// Does the process at the other end of the connected socket `stream` run
/// as this user and from this executable? Call it on the client side
/// before sending anything; `Ok(false)` means "not our app".
#[cfg(unix)]
pub fn unix_peer_is_us(stream: &tokio::net::UnixStream) -> io::Result<bool> {
    let cred = stream.peer_cred()?;
    if cred.uid() != current_uid() {
        return Ok(false);
    }
    let pid = cred
        .pid()
        .and_then(|p| u32::try_from(p).ok())
        .ok_or_else(|| io::Error::new(io::ErrorKind::Unsupported, "the peer's process id is unknown"))?;
    Ok(same_exe(&process_exe(pid)?, &current_exe_canonical()?))
}

#[cfg(target_os = "macos")]
extern "C" {
    fn proc_pidpath(pid: i32, buf: *mut u8, size: u32) -> i32;
    fn confstr(name: i32, buf: *mut u8, len: usize) -> usize;
}

/// `PROC_PIDPATHINFO_MAXSIZE` (4 × `MAXPATHLEN`).
#[cfg(target_os = "macos")]
const PROC_PIDPATHINFO_MAXSIZE: usize = 4096;
/// `_CS_DARWIN_USER_TEMP_DIR` from `<unistd.h>`.
#[cfg(target_os = "macos")]
const CS_DARWIN_USER_TEMP_DIR: i32 = 65537;

/// The canonical executable path of process `pid`.
#[cfg(target_os = "macos")]
pub fn process_exe(pid: u32) -> io::Result<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    let pid = i32::try_from(pid).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "bad pid"))?;
    let mut buf = vec![0u8; PROC_PIDPATHINFO_MAXSIZE];
    // SAFETY: `buf` holds PROC_PIDPATHINFO_MAXSIZE bytes, the size passed.
    let n = unsafe { proc_pidpath(pid, buf.as_mut_ptr(), PROC_PIDPATHINFO_MAXSIZE as u32) };
    let n = usize::try_from(n)
        .ok()
        .filter(|&n| n > 0)
        .ok_or_else(io::Error::last_os_error)?;
    std::fs::canonicalize(std::ffi::OsStr::from_bytes(&buf[..n.min(buf.len())]))
}

/// The canonical executable path of process `pid`.
#[cfg(target_os = "linux")]
pub fn process_exe(pid: u32) -> io::Result<PathBuf> {
    std::fs::canonicalize(std::fs::read_link(format!("/proc/{pid}/exe"))?)
}

/// The canonical executable path of process `pid`.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "linux"))))]
pub fn process_exe(_pid: u32) -> io::Result<PathBuf> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "no process path on this system",
    ))
}

/// The per-user temp folder (`/var/folders/…/T/`, 0700, owned by the user)
/// from `confstr(_CS_DARWIN_USER_TEMP_DIR)`. Never `$TMPDIR` (S2).
#[cfg(target_os = "macos")]
pub fn darwin_user_temp_dir() -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    // SAFETY: a null buffer with length 0 asks for the size (NUL included).
    let need = unsafe { confstr(CS_DARWIN_USER_TEMP_DIR, std::ptr::null_mut(), 0) };
    if need == 0 {
        return None;
    }
    let mut buf = vec![0u8; need];
    // SAFETY: `buf` holds `need` bytes, the length passed.
    let got = unsafe { confstr(CS_DARWIN_USER_TEMP_DIR, buf.as_mut_ptr(), buf.len()) };
    if got == 0 || got > buf.len() {
        return None;
    }
    let s = &buf[..got - 1]; // drop the NUL
    (!s.is_empty() && s[0] == b'/').then(|| PathBuf::from(std::ffi::OsStr::from_bytes(s)))
}

// --------------------------------------------------------------- Windows

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    use std::io;
    use std::os::windows::ffi::OsStringExt;
    use std::os::windows::io::RawHandle;
    use std::path::PathBuf;

    type Handle = *mut c_void;

    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
        fn CloseHandle(h: Handle) -> i32;
        fn GetNamedPipeServerProcessId(pipe: Handle, pid: *mut u32) -> i32;
        fn QueryFullProcessImageNameW(process: Handle, flags: u32, name: *mut u16, size: *mut u32) -> i32;
    }

    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    /// Long enough for any `\\?\` path.
    const MAX_IMAGE_PATH: usize = 32_768;

    /// The process id of the server end of the client pipe `pipe`.
    pub fn pipe_server_pid(pipe: RawHandle) -> io::Result<u32> {
        let mut pid = 0u32;
        // SAFETY: `pipe` is an open client pipe handle; `pid` is written.
        if unsafe { GetNamedPipeServerProcessId(pipe.cast(), &mut pid) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(pid)
    }

    /// The canonical executable path of process `pid`.
    pub fn process_exe(pid: u32) -> io::Result<PathBuf> {
        // SAFETY: plain call; a null result is an error.
        let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if h.is_null() {
            return Err(io::Error::last_os_error());
        }
        let mut buf = vec![0u16; MAX_IMAGE_PATH];
        let mut len = MAX_IMAGE_PATH as u32;
        // SAFETY: `buf` holds `len` UTF-16 units; `h` is open with query rights.
        let ok = unsafe { QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len) };
        let err = io::Error::last_os_error();
        // SAFETY: `h` was opened above and is closed once.
        unsafe { CloseHandle(h) };
        if ok == 0 {
            return Err(err);
        }
        let path = PathBuf::from(std::ffi::OsString::from_wide(&buf[..(len as usize).min(buf.len())]));
        std::fs::canonicalize(path)
    }
}

#[cfg(windows)]
pub use win::{pipe_server_pid, process_exe};

/// Does the process serving the client pipe `pipe` run as this user and
/// from this executable? Call it before sending anything; `Ok(false)` means
/// "not our app".
#[cfg(windows)]
pub fn pipe_server_is_us(pipe: std::os::windows::io::RawHandle) -> io::Result<bool> {
    if !crate::winsec::server_is_current_user(pipe)? {
        return Ok(false);
    }
    let pid = pipe_server_pid(pipe)?;
    Ok(same_exe(&process_exe(pid)?, &current_exe_canonical()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_process_exe_is_current_exe() {
        let me = process_exe(std::process::id()).unwrap();
        assert!(same_exe(&me, &current_exe_canonical().unwrap()), "{me:?}");
        assert!(me.is_absolute());
    }

    #[test]
    fn same_exe_rule() {
        assert!(same_exe(Path::new("/a/b"), Path::new("/a/b")));
        assert_eq!(same_exe(Path::new("/A/b"), Path::new("/a/b")), cfg!(windows));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn unix_peer_is_us_for_own_listener() {
        let s = crate::paths::tests::Scratch::new("peer");
        let sock = s.0.join("p.sock");
        let listener = tokio::net::UnixListener::bind(&sock).unwrap();
        let accept = tokio::spawn(async move { listener.accept().await.map(|(c, _)| c) });
        let client = tokio::net::UnixStream::connect(&sock).await.unwrap();
        let server_side = accept.await.unwrap().unwrap();
        assert!(unix_peer_is_us(&client).unwrap(), "client sees this test process");
        assert!(unix_peer_is_us(&server_side).unwrap());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn darwin_temp_dir_is_short_private_and_ours() {
        use std::os::unix::fs::MetadataExt;
        let t = darwin_user_temp_dir().unwrap();
        assert!(t.as_os_str().len() <= 60, "{t:?}");
        let m = std::fs::metadata(&t).unwrap();
        assert!(m.is_dir());
        assert_eq!(m.uid(), current_uid());
        assert_eq!(m.mode() & 0o077, 0, "{t:?} mode {:o}", m.mode());
    }
}
