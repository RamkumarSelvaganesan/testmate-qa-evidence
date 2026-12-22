//! Safe wrappers over the nm-host peer checks (spec-mcp.md L-E3 §2 and §8
//! item 12: the FFI lives in nm-host `procpath.rs`; this crate keeps no
//! `unsafe`). Any error reads as "not ours".

/// Child side, before sending anything: the socket is served by this same
/// executable running as this user.
#[cfg(unix)]
pub(crate) fn server_is_us(s: &tokio::net::UnixStream) -> bool {
    testmate_nm_host::procpath::unix_peer_is_us(s).unwrap_or(false)
}

#[cfg(windows)]
pub(crate) fn server_is_us(p: &tokio::net::windows::named_pipe::NamedPipeClient) -> bool {
    use std::os::windows::io::AsRawHandle;
    testmate_nm_host::procpath::pipe_server_is_us(p.as_raw_handle()).unwrap_or(false)
}

/// App side, on accept: the client runs as this user (`getpeereid`).
#[cfg(unix)]
pub(crate) fn client_is_same_user(s: &tokio::net::UnixStream) -> bool {
    s.peer_cred()
        .is_ok_and(|c| c.uid() == testmate_nm_host::procpath::current_uid())
}

#[cfg(windows)]
pub(crate) fn client_is_same_user(p: &tokio::net::windows::named_pipe::NamedPipeServer) -> bool {
    use std::os::windows::io::AsRawHandle;
    testmate_nm_host::winsec::client_is_current_user(p.as_raw_handle()).unwrap_or(false)
}
