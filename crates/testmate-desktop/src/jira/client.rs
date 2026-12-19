//! Jira Cloud REST v3 over HTTPS (spec J2, J-R1, J-R2). Redirects are off,
//! the host must resolve to public addresses only (and is pinned to them),
//! and the token goes only to the site or the scoped-token gateway.

use std::time::Duration;

use base64::Engine as _;
use reqwest::header::{HeaderValue, AUTHORIZATION, RETRY_AFTER};
use reqwest::{RequestBuilder, Response, StatusCode};
use serde_json::Value;
use testmate_core::jira::{self as rules, Failure, RemoteFile, TOO_LARGE};

/// A Jira failure with a plain message for the tester (never the token).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub(crate) struct JiraError {
    pub failure: Failure,
    pub message: String,
}

impl JiraError {
    pub(crate) fn new(failure: Failure, message: impl Into<String>) -> Self {
        JiraError {
            failure,
            message: message.into(),
        }
    }
}

/// Scopes a scoped token needs (J-R2 item 9).
pub(crate) const SCOPES_NEEDED: &str = "read:jira-user, read:jira-work and write:jira-work";

/// What the client needs to sign in. Not `Debug`, so the token never prints.
pub(crate) struct Creds {
    pub site: String,
    pub email: String,
    pub token: String,
    pub scoped: bool,
    pub cloud_id: String,
}

/// The site's attachment settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AttachmentMeta {
    pub enabled: bool,
    pub upload_limit: Option<u64>,
}

/// A signed-in client. Not `Debug` (it holds the auth header).
pub(crate) struct Client {
    http: reqwest::Client,
    base: String,
    host: String,
    auth: HeaderValue,
    jitter: fn() -> u64,
}

fn random_jitter() -> u64 {
    let mut b = [0u8; 2];
    let _ = getrandom::fill(&mut b);
    u64::from(u16::from_le_bytes(b)) % (rules::MAX_JITTER_MS + 1)
}

pub(crate) fn auth_header(email: &str, token: &str) -> Result<HeaderValue, JiraError> {
    let raw = base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", email.trim(), token.trim()));
    let mut v = HeaderValue::from_str(&format!("Basic {raw}"))
        .map_err(|_| JiraError::new(Failure::Auth, "The email or token has characters Jira can't take."))?;
    v.set_sensitive(true);
    Ok(v)
}

fn builder() -> reqwest::ClientBuilder {
    crate::jira::install_tls();
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(300))
        .user_agent(concat!("TestmateQAEvidence/", env!("CARGO_PKG_VERSION")))
}

/// Resolve `host` and refuse private, loopback and link-local answers;
/// the client is then pinned to the checked addresses. The host is resolved
/// and checked every time; the client (its connection pool and TLS
/// sessions) is reused while the host keeps the same addresses, so prepare
/// and upload share one connection.
async fn checked_client(host: &str) -> Result<reqwest::Client, JiraError> {
    type Pinned = (String, Vec<std::net::SocketAddr>, reqwest::Client);
    static LAST: std::sync::Mutex<Vec<Pinned>> = std::sync::Mutex::new(Vec::new());
    let addrs: Vec<std::net::SocketAddr> = tokio::net::lookup_host((host, 443))
        .await
        .map_err(|_| {
            JiraError::new(
                Failure::Network,
                format!("Can't reach {host}. Check the address and the network."),
            )
        })?
        .collect();
    if addrs.is_empty() {
        return Err(JiraError::new(Failure::Network, format!("Can't reach {host}.")));
    }
    if addrs.iter().any(|a| rules::is_blocked_ip(a.ip())) {
        return Err(JiraError::new(
            Failure::Forbidden,
            format!("{host} points to a private or local network address, so the token is not sent there."),
        ));
    }
    let mut last = LAST.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((_, _, http)) = last.iter().find(|(h, a, _)| h == host && *a == addrs) {
        return Ok(http.clone());
    }
    let http = builder()
        .https_only(true)
        .resolve_to_addrs(host, &addrs)
        .build()
        .map_err(|e| JiraError::new(Failure::Network, format!("The connection could not be set up ({e}).")))?;
    // The site and the scoped-token gateway: two hosts at most in practice.
    last.retain(|(h, _, _)| h != host);
    last.truncate(3);
    last.push((host.to_string(), addrs, http.clone()));
    Ok(http)
}

/// The test-only base URL (J-R2 item 2): `http://127.0.0.1:<port>`, never
/// in release builds.
#[cfg(any(test, debug_assertions))]
fn test_base() -> Option<String> {
    std::env::var("TESTMATE_JIRA_TEST_BASE")
        .ok()
        .filter(|b| b.starts_with("http://127.0.0.1:"))
        .map(|b| b.trim_end_matches('/').to_string())
}

#[cfg(not(any(test, debug_assertions)))]
fn test_base() -> Option<String> {
    None
}

/// Read the site's cloudId from `<site>/_edge/tenant_info` (J-R1 item 3). No token is sent.
pub(crate) async fn fetch_cloud_id(site: &str) -> Result<String, JiraError> {
    let (http, url) = match test_base() {
        Some(b) => (
            builder()
                .build()
                .map_err(|e| JiraError::new(Failure::Network, format!("The connection could not be set up ({e}).")))?,
            format!("{b}/_edge/tenant_info"),
        ),
        None => {
            let site = rules::clean_site(site).map_err(|m| JiraError::new(Failure::NotFound, m))?;
            (
                checked_client(rules::site_host(&site)).await?,
                format!("{site}/_edge/tenant_info"),
            )
        }
    };
    let v: Value = http
        .get(url)
        .send()
        .await
        .map_err(|_| JiraError::new(Failure::Network, format!("Can't reach {site}.")))?
        .json()
        .await
        .map_err(|_| {
            JiraError::new(
                Failure::NotFound,
                "This site did not return its cloud ID. Check the site address.",
            )
        })?;
    v["cloudId"]
        .as_str()
        .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .map(str::to_string)
        .ok_or_else(|| {
            JiraError::new(
                Failure::NotFound,
                "This site did not return its cloud ID. Check the site address.",
            )
        })
}

impl Client {
    /// Sign in to the site (classic token) or the gateway (scoped token).
    pub(crate) async fn connect(c: &Creds) -> Result<Client, JiraError> {
        let auth = auth_header(&c.email, &c.token)?;
        #[cfg(any(test, debug_assertions))]
        if let Some(base) = test_base() {
            return Self::plain(&base, auth);
        }
        let site = rules::clean_site(&c.site).map_err(|m| JiraError::new(Failure::NotFound, m))?;
        let base = if c.scoped {
            if c.cloud_id.is_empty() {
                return Err(JiraError::new(
                    Failure::NotFound,
                    "Test the connection first to read the site's cloud ID.",
                ));
            }
            format!("{}{}", rules::GATEWAY, c.cloud_id)
        } else {
            site
        };
        let host = base
            .strip_prefix("https://")
            .and_then(|r| r.split('/').next())
            .unwrap_or_default()
            .to_string();
        let http = checked_client(&host).await?;
        Ok(Client {
            http,
            base,
            host,
            auth,
            jitter: random_jitter,
        })
    }

    /// A client for a local mock server (tests only).
    #[cfg(any(test, debug_assertions))]
    pub(crate) fn plain(base: &str, auth: HeaderValue) -> Result<Client, JiraError> {
        let http = builder()
            .build()
            .map_err(|e| JiraError::new(Failure::Network, e.to_string()))?;
        Ok(Client {
            http,
            base: base.trim_end_matches('/').to_string(),
            host: base.to_string(),
            auth,
            jitter: || 0,
        })
    }

    /// For tests: a client with these credentials against `base`.
    #[cfg(test)]
    pub(crate) fn for_test(base: &str) -> Client {
        let auth = auth_header("ana@example.com", "t0ken").unwrap_or_else(|_| HeaderValue::from_static("x"));
        Self::plain(base, auth).unwrap_or_else(|e| panic!("{e}"))
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    fn unreachable(&self) -> JiraError {
        JiraError::new(
            Failure::Network,
            format!(
                "Can't reach {}. The upload is kept and sent when the network is back.",
                self.host
            ),
        )
    }

    fn status_error(&self, code: StatusCode, body: &str) -> JiraError {
        let n = code.as_u16();
        let f = Failure::from_status(n);
        let scope = if body.to_lowercase().contains("scope") {
            format!(" The token is missing a scope: it needs {SCOPES_NEEDED}.")
        } else {
            String::new()
        };
        let msg = match f {
            Failure::Auth => {
                format!("Jira did not accept the email or API token (401).{scope} Check them in Settings → Jira.")
            }
            Failure::Forbidden => format!("Your Jira account is not allowed to do this (403).{scope}"),
            Failure::NotFound => "Jira could not find it, or you can't see it (404).".to_string(),
            Failure::TooLarge => TOO_LARGE.to_string(),
            Failure::RateLimited => "Jira is busy (too many requests). The upload is queued and retried.".to_string(),
            _ if n >= 500 => format!("Jira had a problem ({n}). The upload is queued and retried."),
            _ => format!("Jira answered {n}. The upload is queued."),
        };
        JiraError::new(f, msg)
    }

    /// Send with the auth header; on 429 wait `Retry-After` + jitter, at most 3 tries.
    async fn send(&self, make: impl Fn() -> RequestBuilder) -> Result<Response, JiraError> {
        let mut attempt = 1;
        loop {
            let resp = make()
                .header(AUTHORIZATION, self.auth.clone())
                .send()
                .await
                .map_err(|_| self.unreachable())?;
            let code = resp.status();
            if code.is_success() {
                return Ok(resp);
            }
            if code == StatusCode::TOO_MANY_REQUESTS {
                let after = resp
                    .headers()
                    .get(RETRY_AFTER)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.trim().parse::<u64>().ok());
                if let Some(ms) = rules::retry_wait(attempt, after, (self.jitter)()) {
                    tokio::time::sleep(Duration::from_millis(ms)).await;
                    attempt += 1;
                    continue;
                }
            }
            let body = resp.text().await.unwrap_or_default();
            return Err(self.status_error(code, &body));
        }
    }

    async fn get_json(&self, path: &str) -> Result<Value, JiraError> {
        let url = self.url(path);
        self.send(|| self.http.get(&url).header("Accept", "application/json"))
            .await?
            .json()
            .await
            .map_err(|_| JiraError::new(Failure::Network, "Jira sent an answer the app could not read."))
    }

    /// `GET /rest/api/3/myself` → the display name.
    pub(crate) async fn myself(&self) -> Result<String, JiraError> {
        let v = self.get_json("/rest/api/3/myself").await?;
        Ok(v["displayName"].as_str().unwrap_or("you").to_string())
    }

    /// `GET /rest/api/3/issue/{key}?fields=attachment`: the issue exists;
    /// its attachments (J-R1 item 6).
    pub(crate) async fn attachments(&self, key: &str) -> Result<Vec<RemoteFile>, JiraError> {
        let v = self
            .get_json(&format!("/rest/api/3/issue/{key}?fields=attachment"))
            .await
            .map_err(|e| match e.failure {
                Failure::NotFound => {
                    JiraError::new(Failure::NotFound, format!("Issue {key} not found or you can't see it."))
                }
                _ => e,
            })?;
        let list = v["fields"]["attachment"].as_array().cloned().unwrap_or_default();
        Ok(list
            .iter()
            .map(|a| RemoteFile {
                id: id_of(&a["id"]),
                name: a["filename"].as_str().unwrap_or_default().to_string(),
                size: a["size"].as_u64().unwrap_or(0),
            })
            .collect())
    }

    /// `GET /rest/api/3/mypermissions`: the missing ones of attach and comment.
    pub(crate) async fn missing_permissions(&self, key: &str) -> Result<Vec<&'static str>, JiraError> {
        let v = self
            .get_json(&format!(
                "/rest/api/3/mypermissions?issueKey={key}&permissions=CREATE_ATTACHMENTS,ADD_COMMENTS"
            ))
            .await?;
        Ok([
            ("CREATE_ATTACHMENTS", "add attachments"),
            ("ADD_COMMENTS", "add comments"),
        ]
        .into_iter()
        .filter(|(k, _)| v["permissions"][k]["havePermission"].as_bool() != Some(true))
        .map(|(_, label)| label)
        .collect())
    }

    /// `GET /rest/api/3/attachment/meta`. A failure or redirect means the
    /// limit is unknown, not a stop (J-R2 item 5).
    pub(crate) async fn attachment_meta(&self) -> AttachmentMeta {
        match self.get_json("/rest/api/3/attachment/meta").await {
            Ok(v) => AttachmentMeta {
                enabled: v["enabled"].as_bool().unwrap_or(true),
                upload_limit: v["uploadLimit"].as_u64(),
            },
            Err(_) => AttachmentMeta {
                enabled: true,
                upload_limit: None,
            },
        }
    }

    /// Every comment as (id, joined text), paging to the end (J-R1 item 6).
    pub(crate) async fn comments(&self, key: &str) -> Result<Vec<(String, String)>, JiraError> {
        let mut out = Vec::new();
        let mut start = 0u64;
        loop {
            let v = self
                .get_json(&format!(
                    "/rest/api/3/issue/{key}/comment?startAt={start}&maxResults=100"
                ))
                .await?;
            let page = v["comments"].as_array().cloned().unwrap_or_default();
            let total = v["total"].as_u64().unwrap_or(0);
            for c in &page {
                out.push((id_of(&c["id"]), rules::adf_text(&c["body"])));
            }
            start += page.len() as u64;
            if page.is_empty() || start >= total {
                return Ok(out);
            }
        }
    }

    /// Multipart POST of one file (field `file`, `X-Atlassian-Token: no-check`).
    /// A 401 here after sign-in passed means the file was too large
    /// (JRACLOUD-75756, J-R2 item 5).
    pub(crate) async fn attach(&self, key: &str, name: &str, bytes: &[u8]) -> Result<Vec<String>, JiraError> {
        let url = self.url(&format!("/rest/api/3/issue/{key}/attachments"));
        let resp = self
            .send(|| {
                let part = reqwest::multipart::Part::bytes(bytes.to_vec()).file_name(name.to_string());
                self.http
                    .post(&url)
                    .header("X-Atlassian-Token", "no-check")
                    .multipart(reqwest::multipart::Form::new().part("file", part))
            })
            .await
            .map_err(|e| match e.failure {
                Failure::Auth | Failure::TooLarge => JiraError::new(Failure::TooLarge, TOO_LARGE),
                _ => e,
            })?;
        let v: Value = resp.json().await.unwrap_or(Value::Null);
        Ok(v.as_array()
            .map(|a| a.iter().map(|x| id_of(&x["id"])).collect())
            .unwrap_or_default())
    }

    /// POST the comment `{ "body": <ADF> }`; returns its ID.
    pub(crate) async fn add_comment(&self, key: &str, body: &Value) -> Result<String, JiraError> {
        let url = self.url(&format!("/rest/api/3/issue/{key}/comment"));
        let v: Value = self
            .send(|| self.http.post(&url).json(body))
            .await?
            .json()
            .await
            .unwrap_or(Value::Null);
        Ok(id_of(&v["id"]))
    }

    /// The browser link of an issue.
    pub(crate) fn issue_url(site: &str, key: &str) -> String {
        format!("{}/browse/{key}", site.trim_end_matches('/'))
    }
}

fn id_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}
