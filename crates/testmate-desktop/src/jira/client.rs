//! Jira Cloud REST v3 over HTTPS (spec J2, J-R1, J-R2). Redirects are off,
//! the host must resolve to public addresses only (and is pinned to them),
//! and the token goes only to the site or the scoped-token gateway.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use base64::Engine as _;
use reqwest::header::{HeaderValue, AUTHORIZATION, RETRY_AFTER};
use reqwest::{RequestBuilder, Response, StatusCode};
use serde_json::Value;
use testmate_core::jira::{self as rules, bug, Failure, RemoteFile, TOO_LARGE};

/// A Jira failure with a plain message for the tester (never the token).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub(crate) struct JiraError {
    pub failure: Failure,
    pub message: String,
    /// F18-7: the `Retry-After` of a 429 that was not waited for (seconds).
    pub retry_after_s: Option<u64>,
    /// F18-3/F18-4: files already on the issue when the tester stopped.
    pub sent_files: usize,
}

impl JiraError {
    pub(crate) fn new(failure: Failure, message: impl Into<String>) -> Self {
        JiraError {
            failure,
            message: message.into(),
            retry_after_s: None,
            sent_files: 0,
        }
    }
}

/// F18-7: a `Retry-After` value in seconds: a number, or an HTTP-date
/// (`Wed, 21 Oct 2026 07:28:00 GMT`) counted from `now`. A date in the
/// past is 0; anything else is `None`.
pub(crate) fn retry_after_secs(v: &str, now: chrono::DateTime<chrono::Utc>) -> Option<u64> {
    let v = v.trim();
    if let Ok(n) = v.parse::<u64>() {
        return Some(n);
    }
    let at = chrono::DateTime::parse_from_rfc2822(v).ok()?;
    Some(u64::try_from((at.with_timezone(&chrono::Utc) - now).num_seconds()).unwrap_or(0))
}

fn retry_after_of(resp: &Response) -> Option<u64> {
    resp.headers()
        .get(RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| retry_after_secs(v, chrono::Utc::now()))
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
    /// F18-12: seconds of the 429 back-off now running (0 = none).
    waiting: AtomicU64,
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
            waiting: AtomicU64::new(0),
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
            waiting: AtomicU64::new(0),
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
            Failure::Server => format!("Jira had a problem ({n}). It tries again by itself."),
            Failure::Rejected => {
                let why = jira_messages(body);
                let why = why.trim_end_matches('.').replace(" (400)", "");
                format!("Jira refused the request ({n}): {why}. Sending it again unchanged won't help.")
            }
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
            let mut after = None;
            if code == StatusCode::TOO_MANY_REQUESTS {
                after = retry_after_of(&resp);
                if let Some(ms) = rules::retry_wait(attempt, after, (self.jitter)()) {
                    self.waiting.store(ms.div_ceil(1000), Ordering::SeqCst);
                    tokio::time::sleep(Duration::from_millis(ms)).await;
                    self.waiting.store(0, Ordering::SeqCst);
                    attempt += 1;
                    continue;
                }
            }
            let body = resp.text().await.unwrap_or_default();
            let mut e = self.status_error(code, &body);
            e.retry_after_s = after;
            return Err(e);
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

    /// Every comment with its author and times (Check against Jira, P2-3),
    /// paging to the end like [`Client::comments`].
    pub(crate) async fn comment_records(&self, key: &str) -> Result<Vec<CommentRec>, JiraError> {
        let mut out = Vec::new();
        let mut start = 0u64;
        loop {
            let v = self
                .get_json(&format!(
                    "/rest/api/3/issue/{key}/comment?startAt={start}&maxResults=100&orderBy=created"
                ))
                .await?;
            let page = v["comments"].as_array().cloned().unwrap_or_default();
            let total = v["total"].as_u64().unwrap_or(0);
            for c in &page {
                let s = |v: &Value| v.as_str().map(str::to_string);
                out.push(CommentRec {
                    id: id_of(&c["id"]),
                    text: rules::adf_text(&c["body"]),
                    author_id: s(&c["author"]["accountId"]),
                    author_name: s(&c["author"]["displayName"]),
                    created: s(&c["created"]),
                    updated: s(&c["updated"]),
                });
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
            .await;
        let resp = match resp {
            Ok(r) => r,
            // F18-15: a 401 on an attachment is Jira's "too large" quirk
            // (JRACLOUD-75756) only while sign-in still works; a revoked
            // token is a sign-in problem (reconnect), not a size fallback.
            Err(e) if e.failure == Failure::Auth => {
                return Err(match self.myself().await {
                    Ok(_) => JiraError::new(Failure::TooLarge, TOO_LARGE),
                    Err(m) if m.failure == Failure::Auth => m,
                    Err(_) => e,
                })
            }
            Err(e) if e.failure == Failure::TooLarge => return Err(JiraError::new(Failure::TooLarge, TOO_LARGE)),
            Err(e) => return Err(e),
        };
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

    async fn get_query(&self, path: &str, query: &[(&str, String)]) -> Result<Value, JiraError> {
        let url = self.url(path);
        self.send(|| self.http.get(&url).query(query).header("Accept", "application/json"))
            .await?
            .json()
            .await
            .map_err(|_| JiraError::new(Failure::Network, "Jira sent an answer the app could not read."))
    }

    /// Read a paged list to the end (`startAt`/`maxResults`, K-R1 item 3).
    /// `list` names the array; createmeta has used `issueTypes`, `fields`,
    /// `values` and `results`, so each is tried.
    async fn paged(&self, path: &str) -> Result<Vec<Value>, JiraError> {
        const PAGE: u64 = 50;
        const MAX_PAGES: usize = 100;
        let mut out: Vec<Value> = Vec::new();
        for _ in 0..MAX_PAGES {
            let v = self
                .get_query(
                    path,
                    &[("startAt", out.len().to_string()), ("maxResults", PAGE.to_string())],
                )
                .await?;
            let page = ["issueTypes", "fields", "values", "results"]
                .iter()
                .find_map(|k| v[*k].as_array())
                .cloned()
                .unwrap_or_default();
            let n = page.len();
            out.extend(page);
            let total = v["total"].as_u64();
            let done = n == 0
                || v["isLast"].as_bool() == Some(true)
                || total.is_some_and(|t| out.len() as u64 >= t)
                || (total.is_none() && (n as u64) < PAGE);
            if done {
                break;
            }
        }
        Ok(out)
    }

    /// `GET /rest/api/3/issue/createmeta/{project}/issuetypes`: (id, name)
    /// of the issue types one can create there.
    pub(crate) async fn issue_types(&self, project: &str) -> Result<Vec<(String, String)>, JiraError> {
        let list = self
            .paged(&format!("/rest/api/3/issue/createmeta/{project}/issuetypes"))
            .await
            .map_err(|e| project_error(e, project))?;
        Ok(list
            .iter()
            .filter(|t| t["subtask"].as_bool() != Some(true))
            .map(|t| (id_of(&t["id"]), t["name"].as_str().unwrap_or_default().to_string()))
            // The id goes into the createmeta path: digits only.
            .filter(|(id, name)| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()) && !name.is_empty())
            .collect())
    }

    /// `GET /rest/api/3/issue/createmeta/{project}/issuetypes/{id}`: the
    /// create screen's fields, every page.
    pub(crate) async fn create_fields(&self, project: &str, type_id: &str) -> Result<Vec<Value>, JiraError> {
        self.paged(&format!("/rest/api/3/issue/createmeta/{project}/issuetypes/{type_id}"))
            .await
            .map_err(|e| project_error(e, project))
    }

    /// `GET /rest/api/3/issueLinkType`: the link type names. A 404 means
    /// linking is off on the site (K-R1 item 16).
    pub(crate) async fn link_types(&self) -> Result<Vec<String>, JiraError> {
        let v = self
            .get_json("/rest/api/3/issueLinkType")
            .await
            .map_err(|e| match e.failure {
                Failure::NotFound => JiraError::new(Failure::NotFound, bug::B_NOLINK),
                _ => e,
            })?;
        Ok(v["issueLinkTypes"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|t| t["name"].as_str())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default())
    }

    /// `GET /rest/api/3/search/jql` (the old `/search` is removed): issues
    /// with `fields`; `reconcile` passes issue ids for read-after-write
    /// consistency (K-R1 item 1).
    pub(crate) async fn search_jql(
        &self,
        jql: &str,
        fields: &str,
        max: usize,
        reconcile: &[String],
    ) -> Result<Vec<Value>, JiraError> {
        let mut q = vec![
            ("jql", jql.to_string()),
            ("fields", fields.to_string()),
            ("maxResults", max.to_string()),
        ];
        q.extend(
            reconcile
                .iter()
                .filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()))
                .map(|id| ("reconcileIssues", id.clone())),
        );
        let v = self.get_query("/rest/api/3/search/jql", &q).await?;
        Ok(v["issues"].as_array().cloned().unwrap_or_default())
    }

    /// `GET /rest/api/3/issue/{key}?fields=summary,status,issuelinks,attachment`.
    pub(crate) async fn issue_brief(&self, key: &str) -> Result<IssueBrief, JiraError> {
        let v = self
            .get_json(&format!(
                "/rest/api/3/issue/{key}?fields=summary,status,issuelinks,attachment"
            ))
            .await
            .map_err(|e| match e.failure {
                Failure::NotFound => {
                    JiraError::new(Failure::NotFound, format!("Issue {key} not found or you can't see it."))
                }
                _ => e,
            })?;
        Ok(IssueBrief::from_json(&v))
    }

    /// `GET /rest/api/3/mypermissions?projectKey=`: which of create issue,
    /// add attachments and link issues are missing (K-R1 item 16).
    pub(crate) async fn missing_project_permissions(&self, project: &str) -> Result<Vec<&'static str>, JiraError> {
        let v = self
            .get_query(
                "/rest/api/3/mypermissions",
                &[
                    ("projectKey", project.to_string()),
                    (
                        "permissions",
                        "CREATE_ISSUES,CREATE_ATTACHMENTS,LINK_ISSUES".to_string(),
                    ),
                ],
            )
            .await
            .map_err(|e| project_error(e, project))?;
        Ok([
            ("CREATE_ISSUES", "create issues"),
            ("CREATE_ATTACHMENTS", "add attachments"),
            ("LINK_ISSUES", "link issues"),
        ]
        .into_iter()
        .filter(|(k, _)| v["permissions"][k]["havePermission"].as_bool() != Some(true))
        .map(|(_, label)| label)
        .collect())
    }

    /// `POST /rest/api/3/issueLink`: the bug is outward, the tested issue inward.
    pub(crate) async fn create_link(&self, link_type: &str, bug_key: &str, tested: &str) -> Result<(), JiraError> {
        let url = self.url("/rest/api/3/issueLink");
        let body = bug::link_body(link_type, bug_key, tested);
        self.send(|| self.http.post(&url).json(&body)).await.map(|_| ())
    }

    /// `POST /rest/api/3/issue`. Never retried after it may have reached
    /// Jira: a lost answer is [`Created::Unknown`] (K-R1 item 1, K-R3 rule 12).
    pub(crate) async fn create_issue(&self, body: &Value) -> Created {
        let url = self.url("/rest/api/3/issue");
        let mut attempt = 1;
        loop {
            let sent = self
                .http
                .post(&url)
                .header(AUTHORIZATION, self.auth.clone())
                .header("Accept", "application/json")
                .json(body)
                .send()
                .await;
            let resp = match sent {
                Ok(r) => r,
                Err(e) if e.is_connect() || e.is_builder() => return Created::NotSent(self.unreachable()),
                Err(_) => return Created::Unknown(self.unreachable()),
            };
            let code = resp.status();
            if code.is_success() {
                let v: Value = match resp.json().await {
                    Ok(v) => v,
                    Err(_) => return Created::Unknown(self.unreachable()),
                };
                // The key goes into later URL paths: only a well-formed key counts.
                let id = id_of(&v["id"]);
                return match v["key"].as_str().and_then(bug::clean_key) {
                    Some(key) => Created::Ok { id, key },
                    None => Created::Unknown(self.unreachable()),
                };
            }
            if code == StatusCode::TOO_MANY_REQUESTS {
                let after = retry_after_of(&resp);
                if let Some(ms) = rules::retry_wait(attempt, after, (self.jitter)()) {
                    tokio::time::sleep(Duration::from_millis(ms)).await;
                    attempt += 1;
                    continue;
                }
                return Created::Refused(self.status_error(code, ""));
            }
            let body = resp.text().await.unwrap_or_default();
            if code.is_server_error() {
                // A gateway error may come after Jira made the issue.
                return Created::Unknown(self.status_error(code, &body));
            }
            let mut e = self.status_error(code, &body);
            if code == StatusCode::BAD_REQUEST {
                e.message = format!("Jira refused the bug: {}", jira_messages(&body));
            }
            return Created::Refused(e);
        }
    }

    /// F18-12: seconds of the 429 wait now running (0 = none).
    pub(crate) fn waiting_s(&self) -> u64 {
        self.waiting.load(Ordering::SeqCst)
    }

    /// The browser link of an issue.
    pub(crate) fn issue_url(site: &str, key: &str) -> String {
        format!("{}/browse/{key}", site.trim_end_matches('/'))
    }
}

/// What a create POST ended with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Created {
    Ok {
        id: String,
        key: String,
    },
    /// Jira answered with an error: nothing was created.
    Refused(JiraError),
    /// The request never left this computer.
    NotSent(JiraError),
    /// Sent, but the answer was lost: the bug may exist.
    Unknown(JiraError),
}

/// An issue's key facts for Link bug and the link dedupe.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IssueBrief {
    pub id: String,
    pub key: String,
    pub summary: String,
    pub status: String,
    pub issuelinks: Value,
    pub attachments: Vec<RemoteFile>,
}

impl IssueBrief {
    pub(crate) fn from_json(v: &Value) -> IssueBrief {
        let f = &v["fields"];
        IssueBrief {
            id: id_of(&v["id"]),
            key: v["key"].as_str().unwrap_or_default().to_string(),
            summary: f["summary"].as_str().unwrap_or_default().to_string(),
            status: f["status"]["name"].as_str().unwrap_or_default().to_string(),
            issuelinks: f["issuelinks"].clone(),
            attachments: f["attachment"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|x| RemoteFile {
                            id: id_of(&x["id"]),
                            name: x["filename"].as_str().unwrap_or_default().to_string(),
                            size: x["size"].as_u64().unwrap_or(0),
                        })
                        .collect()
                })
                .unwrap_or_default(),
        }
    }
}

/// A 404 on a project-level call names the project.
fn project_error(e: JiraError, project: &str) -> JiraError {
    match e.failure {
        Failure::NotFound => JiraError::new(
            Failure::NotFound,
            format!("Project {project} not found, or you can't create issues there."),
        ),
        _ => e,
    }
}

/// Jira's `errorMessages` and `errors` joined, for a 400 (capped).
fn jira_messages(body: &str) -> String {
    let v: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let mut out: Vec<String> = v["errorMessages"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default();
    if let Some(m) = v["errors"].as_object() {
        out.extend(m.iter().filter_map(|(k, v)| v.as_str().map(|t| format!("{k}: {t}"))));
    }
    if out.is_empty() {
        return "it did not say why (400).".into();
    }
    bug::cut_chars(&out.join("; "), 300)
}

/// One issue comment as Check against Jira reads it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CommentRec {
    pub id: String,
    pub text: String,
    pub author_id: Option<String>,
    pub author_name: Option<String>,
    pub created: Option<String>,
    pub updated: Option<String>,
}

fn id_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}
