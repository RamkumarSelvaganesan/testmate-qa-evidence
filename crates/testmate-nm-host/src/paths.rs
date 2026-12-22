//! Data folders, private files and local socket paths shared by the app,
//! the browser host and the `--mcp` child (spec-mcp.md L-E3 §2, L-P0 §2).
//!
//! - [`app_data_dir_fixed`]: the app data folder without any `TESTMATE_*`
//!   override in release builds (S2).
//! - [`create_private_dir`] / [`create_private_file`]: private from the
//!   moment they exist (Unix 0700/0600 and owner checked; Windows a
//!   protected DACL that grants only the current user's SID).
//! - [`nm_socket_path`] / [`mcp_socket_path`]: a macOS socket path must fit
//!   `sun_path` (103 bytes plus the NUL). When the path in the app data
//!   folder is longer (long user names), the socket moves to a folder in the
//!   per-user temp folder from `confstr(_CS_DARWIN_USER_TEMP_DIR)`.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use crate::{HOST_NAME, SOCKET_FILE};

/// MCP folder inside the app data folder (secret and, normally, socket).
pub const MCP_DIR: &str = "mcp";
/// MCP socket file name (macOS and other Unix).
pub const MCP_SOCKET_FILE: &str = "mcp.sock";
/// Debug builds only: overrides the app data folder for the MCP harness.
/// Release builds never read it (S2).
pub const MCP_DIR_ENV: &str = "TESTMATE_MCP_DIR";

/// Longest Unix socket path `bind` takes, in bytes, without the NUL
/// (`sun_path` is 104 bytes on macOS and 108 on Linux).
pub const SUN_PATH_MAX: usize = if cfg!(target_os = "macos") { 103 } else { 107 };

/// The OS per-user data folder (`~/Library/Application Support`,
/// `%LOCALAPPDATA%`, `$XDG_DATA_HOME` or `~/.local/share`), read through
/// `env` so tests can inject it.
pub(crate) fn os_data_dir(env: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let set = |k: &str| env(k).filter(|v| !v.is_empty());
    if cfg!(target_os = "macos") {
        Some(PathBuf::from(set("HOME")?).join("Library/Application Support"))
    } else if cfg!(windows) {
        Some(PathBuf::from(set("LOCALAPPDATA")?))
    } else {
        match set("XDG_DATA_HOME") {
            Some(d) => Some(PathBuf::from(d)),
            None => Some(PathBuf::from(set("HOME")?).join(".local/share")),
        }
    }
}

/// The app data folder for MCP. Release builds ignore every `TESTMATE_*`
/// variable (S2); debug builds take [`MCP_DIR_ENV`] when it is set, so the
/// harness can run against a temp folder. `TESTMATE_NM_DIR` is never read.
pub fn app_data_dir_fixed() -> Option<PathBuf> {
    app_data_dir_fixed_with(cfg!(debug_assertions), &|k| std::env::var_os(k))
}

fn app_data_dir_fixed_with(debug: bool, env: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    if debug {
        if let Some(d) = env(MCP_DIR_ENV).filter(|d| !d.is_empty()) {
            return Some(PathBuf::from(d));
        }
    }
    Some(os_data_dir(env)?.join(HOST_NAME))
}

/// `<app data>/mcp`, from [`app_data_dir_fixed`].
pub fn mcp_dir() -> Option<PathBuf> {
    Some(app_data_dir_fixed()?.join(MCP_DIR))
}

// ----------------------------------------------------------- socket paths

/// The browser-extension socket for the app data folder `app_data`:
/// `<app_data>/nm.sock`, or `<user temp>/io.github.testmate.qaevidence-nm/nm.sock`
/// when that is too long for `sun_path`. The app (bind) and the host
/// (connect) both call this.
pub fn nm_socket_path(app_data: &Path) -> PathBuf {
    nm_socket_path_with(app_data, short_temp_dir().as_deref())
}

/// The MCP socket for the app data folder `app_data`:
/// `<app_data>/mcp/mcp.sock`, or `<user temp>/io.github.testmate.qaevidence-mcp/mcp.sock`
/// when that is too long for `sun_path`. The secret always stays in
/// `<app_data>/mcp/`. The app (bind) and the child (connect) both call this.
pub fn mcp_socket_path(app_data: &Path) -> PathBuf {
    mcp_socket_path_with(app_data, short_temp_dir().as_deref())
}

pub(crate) fn nm_socket_path_with(app_data: &Path, temp: Option<&Path>) -> PathBuf {
    short_socket_path(app_data.join(SOCKET_FILE), "nm", temp)
}

pub(crate) fn mcp_socket_path_with(app_data: &Path, temp: Option<&Path>) -> PathBuf {
    short_socket_path(app_data.join(MCP_DIR).join(MCP_SOCKET_FILE), "mcp", temp)
}

/// `primary` when it fits `sun_path`, else the same file name in
/// `<temp>/<HOST_NAME>-<tag>/`. With no temp folder (not macOS) `primary`
/// is kept and `bind` reports the error.
fn short_socket_path(primary: PathBuf, tag: &str, temp: Option<&Path>) -> PathBuf {
    if primary.as_os_str().len() <= SUN_PATH_MAX {
        return primary;
    }
    match (temp, primary.file_name()) {
        (Some(t), Some(file)) => t.join(format!("{HOST_NAME}-{tag}")).join(file),
        _ => primary,
    }
}

/// The per-user temp folder for short socket paths: macOS
/// `confstr(_CS_DARWIN_USER_TEMP_DIR)`, never `$TMPDIR` (S2). `None`
/// elsewhere.
fn short_temp_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        crate::procpath::darwin_user_temp_dir()
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

/// Server side, before `bind`: create the folder of `sock`. The app data
/// folder itself (the old `nm.sock` place) is created as before; any other
/// folder (`mcp/` or the short fallback) is made with [`create_private_dir`].
pub fn prepare_socket_dir(sock: &Path, app_data: &Path) -> io::Result<()> {
    match sock.parent() {
        Some(p) if p == app_data => std::fs::create_dir_all(p),
        Some(p) => create_private_dir(p),
        None => Err(io::Error::new(io::ErrorKind::InvalidInput, "socket path has no folder")),
    }
}

/// Client side, before `connect`: when `sock` is not directly in the app
/// data folder, its folder must be a real folder owned by this user with no
/// group or other access. An error means "don't connect" (`sockErr: other`).
pub fn check_socket_dir(sock: &Path, app_data: &Path) -> io::Result<()> {
    match sock.parent() {
        Some(p) if p == app_data => Ok(()),
        Some(p) => check_private_dir(p),
        None => Err(io::Error::new(io::ErrorKind::InvalidInput, "socket path has no folder")),
    }
}

// ------------------------------------------------------ private files

/// Create `path` (and its missing parents, with default access) as a folder
/// only this user can use:
/// - Unix: mode 0700 at creation; an existing folder must be a real folder
///   (not a link) owned by this user, and is narrowed to 0700.
/// - Windows: a protected DACL granting only the user's SID (inherited by
///   new files) at creation; an existing folder gets that DACL.
pub fn create_private_dir(path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
        match std::fs::DirBuilder::new().mode(0o700).create(path) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
        let m = std::fs::symlink_metadata(path)?;
        if !m.file_type().is_dir() {
            return Err(io::Error::other("not a plain folder"));
        }
        if m.uid() != crate::procpath::current_uid() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "folder belongs to another user",
            ));
        }
        if m.mode() & 0o077 != 0 {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))?;
        }
        Ok(())
    }
    #[cfg(windows)]
    {
        crate::winsec::create_private_dir(path)
    }
    #[cfg(not(any(unix, windows)))]
    {
        std::fs::create_dir_all(path)
    }
}

/// Create a new file at `path` that only this user can open (Unix 0600,
/// Windows a protected user-only DACL), open for writing. Fails if anything
/// (a file or a link) is already there: write a temp name, then rename.
pub fn create_private_file(path: &Path) -> io::Result<std::fs::File> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
    }
    #[cfg(windows)]
    {
        crate::winsec::create_private_file(path)
    }
    #[cfg(not(any(unix, windows)))]
    {
        std::fs::OpenOptions::new().write(true).create_new(true).open(path)
    }
}

fn check_private_dir(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let m = std::fs::symlink_metadata(path)?;
        if !m.file_type().is_dir() || m.uid() != crate::procpath::current_uid() || m.mode() & 0o077 != 0 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "socket folder is not private to this user",
            ));
        }
        Ok(())
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    #[cfg(unix)]
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A fresh folder in the temp folder, removed on drop.
    #[cfg(unix)]
    pub(crate) struct Scratch(pub PathBuf);

    #[cfg(unix)]
    impl Scratch {
        pub(crate) fn new(tag: &str) -> Self {
            Scratch::in_dir(&std::env::temp_dir(), tag)
        }

        /// Under `/tmp`: short enough to hold a fallback socket folder
        /// (macOS `$TMPDIR` alone is 49 bytes).
        pub(crate) fn short(tag: &str) -> Self {
            Scratch::in_dir(Path::new("/tmp"), tag)
        }

        fn in_dir(base: &Path, tag: &str) -> Self {
            static N: AtomicUsize = AtomicUsize::new(0);
            let p = base.join(format!(
                "tmnm-{tag}-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            Scratch(p)
        }
    }

    #[cfg(unix)]
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let v: Vec<(String, String)> = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        move |k| v.iter().find(|(n, _)| n == k).map(|(_, x)| OsString::from(x))
    }

    #[test]
    fn app_data_dir_fixed_ignores_env_in_release() {
        let env = env_of(&[
            ("HOME", "/Users/qa"),
            ("LOCALAPPDATA", r"C:\Users\qa\AppData\Local"),
            ("XDG_DATA_HOME", "/home/qa/.data"),
            (MCP_DIR_ENV, "/tmp/evil-mcp"),
            (crate::DIR_ENV, "/tmp/evil-nm"),
        ]);
        let release = app_data_dir_fixed_with(false, &env).unwrap();
        let want = os_data_dir(&env).unwrap().join(HOST_NAME);
        assert_eq!(release, want);
        assert!(!release.to_string_lossy().contains("evil"), "{release:?}");
        // Debug builds honour TESTMATE_MCP_DIR (the harness) but never TESTMATE_NM_DIR.
        assert_eq!(
            app_data_dir_fixed_with(true, &env).unwrap(),
            PathBuf::from("/tmp/evil-mcp")
        );
        let no_mcp = env_of(&[
            ("HOME", "/Users/qa"),
            ("LOCALAPPDATA", r"C:\L"),
            (crate::DIR_ENV, "/tmp/evil-nm"),
        ]);
        assert_eq!(
            app_data_dir_fixed_with(true, &no_mcp).unwrap(),
            os_data_dir(&no_mcp).unwrap().join(HOST_NAME)
        );
        if cfg!(target_os = "macos") {
            assert_eq!(
                release,
                PathBuf::from("/Users/qa/Library/Application Support/io.github.testmate.qaevidence")
            );
        }
    }

    // Unix sockets only: Windows uses named pipes, which have no file path.
    #[cfg(unix)]
    #[test]
    fn socket_path_falls_back_for_long_home() {
        let temp = PathBuf::from("/var/folders/ab/abcdefghijklmnopqrstuvwxyz0123/T/");
        let short_home = PathBuf::from("/Users/qa/Library/Application Support").join(HOST_NAME);
        assert_eq!(
            mcp_socket_path_with(&short_home, Some(&temp)),
            short_home.join("mcp/mcp.sock"),
            "short paths stay in the app data folder"
        );
        // A 32-character user name: <app data>/mcp/mcp.sock is 110 bytes.
        let long_home = PathBuf::from(format!("/Users/{}/Library/Application Support", "u".repeat(32))).join(HOST_NAME);
        assert_eq!(long_home.join("mcp/mcp.sock").as_os_str().len(), 110);
        let p = mcp_socket_path_with(&long_home, Some(&temp));
        assert_eq!(p, temp.join("io.github.testmate.qaevidence-mcp/mcp.sock"));
        assert_eq!(p.as_os_str().len(), 91);
        // The browser socket follows the same rule (73 + user bytes).
        let n = nm_socket_path_with(&long_home, Some(&temp));
        assert_eq!(n, temp.join("io.github.testmate.qaevidence-nm/nm.sock"));
        assert_eq!(
            nm_socket_path_with(&short_home, Some(&temp)),
            short_home.join(SOCKET_FILE)
        );
        // No temp folder (not macOS): unchanged, bind reports the error.
        assert_eq!(mcp_socket_path_with(&long_home, None), long_home.join("mcp/mcp.sock"));
        // The edge: exactly SUN_PATH_MAX bytes stays.
        let edge = PathBuf::from(format!("/{}", "e".repeat(SUN_PATH_MAX - 1 - "/nm.sock".len())));
        assert_eq!(nm_socket_path_with(&edge, Some(&temp)).as_os_str().len(), SUN_PATH_MAX);
        assert_eq!(nm_socket_path_with(&edge, Some(&temp)), edge.join(SOCKET_FILE));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn real_socket_paths_fit_sun_path() {
        let long = PathBuf::from(format!("/Users/{}/Library/Application Support", "u".repeat(64))).join(HOST_NAME);
        for p in [mcp_socket_path(&long), nm_socket_path(&long)] {
            assert!(p.as_os_str().len() <= SUN_PATH_MAX, "{p:?}");
            assert!(p.starts_with(crate::procpath::darwin_user_temp_dir().unwrap()), "{p:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn mcp_dir_is_0700() {
        use std::os::unix::fs::PermissionsExt;
        let s = Scratch::new("priv");
        let mode = |p: &Path| std::fs::symlink_metadata(p).unwrap().permissions().mode() & 0o777;
        let dir = s.0.join("app/mcp");
        create_private_dir(&dir).unwrap();
        assert_eq!(mode(&dir), 0o700);
        create_private_dir(&dir).unwrap(); // again: fine
                                           // An older, wider folder is narrowed.
        let wide = s.0.join("wide");
        std::fs::create_dir(&wide).unwrap();
        std::fs::set_permissions(&wide, std::fs::Permissions::from_mode(0o755)).unwrap();
        create_private_dir(&wide).unwrap();
        assert_eq!(mode(&wide), 0o700);
        // A link or a file in its place is refused.
        let link = s.0.join("link");
        std::os::unix::fs::symlink(&dir, &link).unwrap();
        assert!(create_private_dir(&link).is_err());
        let file = s.0.join("file");
        std::fs::write(&file, b"x").unwrap();
        assert!(create_private_dir(&file).is_err());

        // Files: 0600, new only, links not followed.
        let secret = dir.join("secret");
        let mut f = create_private_file(&secret).unwrap();
        std::io::Write::write_all(&mut f, b"k").unwrap();
        assert_eq!(mode(&secret), 0o600);
        assert!(create_private_file(&secret).is_err(), "never reuses a file");
        let target = s.0.join("target");
        std::os::unix::fs::symlink(&target, dir.join("dangling")).unwrap();
        assert!(create_private_file(&dir.join("dangling")).is_err());
        assert!(!target.exists(), "the link was not followed");
    }

    #[cfg(unix)]
    #[test]
    fn client_refuses_a_shared_fallback_folder() {
        use std::os::unix::fs::PermissionsExt;
        let s = Scratch::new("chk");
        let app = s.0.join("app");
        let fallback = s.0.join("fb");
        let sock = fallback.join("nm.sock");
        assert!(check_socket_dir(&sock, &app).is_err(), "missing folder");
        prepare_socket_dir(&sock, &app).unwrap();
        check_socket_dir(&sock, &app).unwrap();
        std::fs::set_permissions(&fallback, std::fs::Permissions::from_mode(0o777)).unwrap();
        assert!(check_socket_dir(&sock, &app).is_err(), "group/other access");
        // Directly in the app data folder: unchanged behaviour, no check.
        check_socket_dir(&app.join("nm.sock"), &app).unwrap();
        prepare_socket_dir(&app.join("nm.sock"), &app).unwrap();
        assert!(app.is_dir());
    }

    /// ★ The browser socket works when `<app data>/nm.sock` is longer than
    /// `sun_path` (mac user names over 30 bytes). The old rule bound
    /// `<app data>/nm.sock` as is, so `bind` failed with "path too long".
    #[cfg(unix)]
    #[tokio::test]
    async fn nm_socket_falls_back_for_long_app_data_dir() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let s = Scratch::new("long");
        // An app data folder like /Users/<40-byte name>/Library/Application Support/io.github…
        let app =
            s.0.join("u".repeat(40))
                .join("Library/Application Support")
                .join(HOST_NAME);
        std::fs::create_dir_all(&app).unwrap();
        assert!(app.join(SOCKET_FILE).as_os_str().len() > SUN_PATH_MAX + 3);
        let temp = Scratch::short("t");
        let sock = nm_socket_path_with(&app, Some(&temp.0));

        // App side: prepare and bind.
        prepare_socket_dir(&sock, &app).unwrap();
        let listener = tokio::net::UnixListener::bind(&sock).expect("bind fits sun_path");
        assert!(sock.as_os_str().len() <= SUN_PATH_MAX, "{sock:?}");
        let server = tokio::spawn(async move {
            let (mut c, _) = listener.accept().await.unwrap();
            let mut b = [0u8; 2];
            c.read_exact(&mut b).await.unwrap();
            b
        });
        // Host side: the same rule, then connect.
        let mut c = crate::connect_app_at(&app, &nm_socket_path_with(&app, Some(&temp.0)))
            .await
            .unwrap();
        c.write_all(b"hi").await.unwrap();
        assert_eq!(&server.await.unwrap(), b"hi");
    }
}
