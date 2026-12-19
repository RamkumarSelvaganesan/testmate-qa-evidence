# Extension ↔ native host protocol, v1

Shared by `extension/` and `crates/testmate-nm-host` (spec `docs/dev/spec-bar-and-review-edit.md`
sections I2 and I3). Change both sides together and bump `v` on any breaking change.

## Transport

- Chrome native messaging with host name `io.github.testmate.qaevidence`. Chrome frames each
  message as a 4-byte little-endian length plus UTF-8 JSON.
- `allowed_origins`: `chrome-extension://cbjepbfkmfpmphabpaohheklpgohmlfa/`.
- The extension calls `connectNative` when its service worker starts and reconnects after 1, 2, 5,
  10, then every 30 seconds. One connection = one host process = one session.
- Size: every message, serialised, is at most **1 MiB (1,048,576 bytes)** in both directions.
- Host ↔ app: a per-user Unix socket (0600, peer-user check) on macOS, or a named pipe on Windows
  whose DACL grants only the current user's SID. The app drops pipe clients of another user, and the
  host checks the pipe server's owner before sending anything (`crates/testmate-nm-host/src/winsec.rs`).

## Envelope

Every message, in both directions:

```json
{ "v": 1, "type": "calls", "seq": 7, "ts": 1766131925123, "payload": "{\"runId\":\"…\",\"calls\":[…]}", "mac": "base64…" }
```

| Field | Type | Meaning |
| --- | --- | --- |
| `v` | integer | Protocol version, `1`. Messages with another value are dropped. |
| `type` | string | One of the types below. Unknown types are dropped and logged. |
| `seq` | integer | Starts at 1 on each connection, +1 per message, separate counter per direction. |
| `ts` | integer | Sender's wall clock, ms since the Unix epoch. The core uses it for the browser clock offset. |
| `payload` | string | The type's payload **as a JSON string**, so the HMAC covers exact bytes and no canonical JSON is needed. |
| `mac` | string | Base64 HMAC-SHA256 (standard alphabet, with padding). Absent only on unsigned types. |

**HMAC input** (UTF-8, `\n` = one LF byte):

```
{v}\n{type}\n{seq}\n{ts}\n{payload}
```

The key is the 32 raw bytes of the session secret (base64 in `welcome`).

**Receiver rules (EC-S7.24).** Drop and log a message when the envelope is malformed, the
`mac` is missing or wrong on a signed type, or `seq` is not greater than the last accepted signed
`seq` on this connection. Unsigned types are exactly: `hello` (extension → host) and `welcome`,
`unavailable` (host → extension).

## Handshake (no pairing code, owner decision 19 Dec)

```
extension                         host                              desktop core
   | -- hello (unsigned) ------------> |                                   |
   |                                   | reads <app data>/nm-secret (0600) |
   |                                   | -- relays hello -----------------> |
   | <------------- welcome (unsigned) |                                   |
   | -- status (signed, idle) -------> | ------------------------------> core verifies HMAC
```

- If the host cannot reach the app (socket missing, secret file missing), it sends `unavailable`
  and exits. The popup then shows "not running or not installed" and links to `INSTALL.md`.
- The app rotates the secret at each start, so after an app restart the host process exits, the
  extension reconnects, and the new `welcome` brings the new secret. A `welcome` received
  mid-run stops the run (`status.reason = "appRestarted"`).
- The extension keeps the secret in service-worker memory only (see Decisions below).

## Messages: extension → host

### `hello` (unsigned)

```json
{ "protocol": 1, "extensionId": "cbjepbfkmfpmphabpaohheklpgohmlfa", "extensionVersion": "0.1.2",
  "browser": "Chrome", "userAgent": "Mozilla/5.0 …" }
```

`browser` is `Chrome`, `Edge` or `Chromium` (Settings → API evidence lists browsers by it).
`extensionVersion` is `manifest.json` `version`; the app compares it with its bundled copy (I6).

### `status`

Sent after `welcome`, when recording starts, when the set of recorded tabs changes, and when
recording stops.

```json
{ "state": "recording", "runId": "run-1", "reason": "attached", "error": null, "since": 1766131925123,
  "tabs": [{ "id": 412, "title": "Checkout", "url": "https://shop.test/checkout?token=•••" }],
  "calls": 12, "console": 1, "stopped": false, "stoppedAt": null, "lastTabs": [], "tabChosenBy": "app" }
```

| Field | Values |
| --- | --- |
| `state` | `recording` or `idle` |
| `runId` | the run, or `null` before any run |
| `reason` | `null`, or why the state changed: `attached` (a tab was added), `target_closed`, `runEnded`, `stoppedByUser` (popup button or the browser's debugging bar), `tabClosed`, `replaced` (a new `runStarted`), `appRestarted`, `disconnected`, `noTab`, `attachFailed` |
| `error` | message for `attachFailed` (for example DevTools blocked by policy), else `null` |
| `since` | when recording of this run started, ms epoch |
| `tabs` | tabs recorded now; the first is the tab under test; URLs and titles are masked |
| `calls`, `console` | counts sent for this run (kept when the tester switches tabs within a run) |
| `stopped` | `true` when the run is still open in the app but this browser is not recording it: `reason` is `stoppedByUser`, `tabClosed`, `attachFailed` or `noTab`. The tester can start again with **Record this tab**. `false` otherwise (added in 0.1.2, F11-2) |
| `stoppedAt` | when recording stopped or failed, ms epoch, or `null` |
| `lastTabs` | with `stopped`: the tabs that were recorded (or the tab that failed to attach), masked like `tabs`; else `[]` |
| `tabChosenBy` | who picked the tab under test: `app` (`runStarted.tabId`), `active` (the active tab when the run started) or `tester` (popup **Record this tab**, F11-22); `null` before any run |

When the tester clicks **Record this tab**, the extension detaches the old tab and sends one
`status` `recording` (reason `attached`, `tabChosenBy: "tester"`) with no `idle` in between.
`since` is then when this tab's recording started.

### `calls` (batch)

```json
{ "runId": "run-1", "calls": [Call, …] }
```

At most **50** calls per batch, and the whole message within 1 MiB. A batch is sent when it is
full, when the next call would not fit, 500 ms after its first call, and at run end.

**Call**

```json
{
  "id": "412/9C1A…/1234.56",
  "tabId": 412,
  "resourceType": "Fetch",
  "method": "POST",
  "url": "https://shop.test/api/pay?api_key=•••",
  "status": 500,
  "statusText": "Internal Server Error",
  "error": null,
  "fromCache": false,
  "startedAt": 1766131925123,
  "durationMs": 182,
  "redirects": [{ "url": "https://shop.test/old", "status": 302 }],
  "request": {
    "headers": { "Authorization": "•••", "Content-Type": "application/json" },
    "body": "{\"card\":\"•••\",\"amount\":5}",
    "bodyTruncated": false
  },
  "response": {
    "headers": { "Content-Type": "application/json" },
    "mimeType": "application/json",
    "body": "{\"error\":\"declined\"}",
    "bodyEncoding": "text",
    "bodySize": 21,
    "bodyTruncated": false
  },
  "_masked": ["url:api_key", "request.headers:Authorization", "request.body:$.card"],
  "_maskedReasons": ["card", "secret"]
}
```

| Field | Notes |
| --- | --- |
| `id` | Unique within the run: `{tabId}/{CDP sessionId or empty}/{CDP requestId}` |
| `resourceType` | `Fetch`, `XHR` or `Document`; nothing else is sent |
| `status` | HTTP status, `0` when there was no response |
| `error` | `null`, the network error (`net::ERR_FAILED`), or `no response (recording stopped)` for a call still pending at run end |
| `fromCache` | served from the disk or prefetch cache |
| `startedAt` | browser wall clock, ms epoch |
| `durationMs` | `null` when unknown |
| `request.body` | `null` when there is none |
| `response.body` | `null` when unavailable or binary |
| `response.bodyEncoding` | `text`, or `binary` (body omitted, size only) |
| `response.bodySize` | bytes before cutting, `null` when unknown |
| `*.bodyTruncated` | the body was cut at 1 MiB of UTF-8 (or shorter so the call fits one message) |
| `_masked` | every masked place once, `<where>:<name or JSON path>`. `where` is `url`, `redirect`, `request.headers`, `request.body`, `response.headers` or `response.body`. JSON paths look like `$.user.cards[0].cvv`; data found in text gives its kind (`response.body:email`). Multipart bodies give `multipart` |
| `_maskedReasons` | the kinds of data masked, sorted (see Masking), for the preview's "masked (email, card)" |

### `console` (batch)

```json
{ "runId": "run-1", "entries": [{ "tabId": 412, "level": "error", "source": "console",
  "id": "run-1/console/1", "suggested": true, "text": "checkout failed password=•••", "textTruncated": false, "url": "https://shop.test/app.js",
  "line": 120, "at": 1766131925301, "_masked": ["text:password"], "_maskedReasons": ["password"] }] }
```

`id` is unique within the run (`{runId}/console/{n}`). `suggested` is `true` for errors and
exceptions and `false` for warnings: the app shows the entries for the tester to choose, ticking
the suggested ones (F11-7); the extension does not decide what is attached. `level` is `error` or `warning`. `source` is `console`, `exception`, or the CDP `Log` source
(`network`, `javascript`, `violation`, …). `line` is 0-based or `null`. `text` is masked and cut at
16 KiB. Batched like calls (50 per batch, 1 MiB).

### `pong`

`{ "nonce": "…" }`, the answer to `ping` (Settings → API evidence → Test).

## Messages: host → extension

| Type | Signed | Payload | Effect |
| --- | --- | --- | --- |
| `welcome` | no | `{ "secret": "<base64, ≥ 32 bytes>" }` | Sets the session secret; the extension answers with `status`. |
| `unavailable` | no | `{ "reason": "appNotRunning" \| "secretMissing" }` | Popup explains; host then exits. |
| `ping` | yes | `{ "nonce": "<1–128 chars>" }` | Extension answers `pong` with the same nonce. |
| `runStarted` | yes | `{ "runId": "<1–128 chars>", "tabId": 412 }` | Stops any current run, then records `tabId`, or the active tab of the last focused window when `tabId` is absent. |
| `runEnded` | yes | `{ "runId": "…" }` | If it is the current run: sends calls still pending as `no response (recording stopped)`, waits for body fetches, flushes both batches, detaches, sends `status` idle `runEnded`. |
| `disconnect` | yes | `{}` | Settings → Disconnect: stops recording and closes the connection. The extension does not retry, but it connects again when its service worker next starts (browser restart or the worker waking after idling) or the tester clicks Try again, so the core must keep refusing a disconnected browser itself. |

## Masking (done in the extension before sending)

Masked values become `"•••"`. `_masked` lists each masked place once; `_maskedReasons` lists the
kinds of data masked in the call or console entry, sorted, from: `secret`, `password`, `otp`,
`pin`, `cvv`, `card`, `email`, `phone`, `address`, `postcode`, `iban`, `account`, `upi`, `pan`,
`aadhaar`, `national-id`, `dob`, `multipart`. The rules live in `mask.js`; the seeded corpus is
`test/pii-corpus.json` (AC-S07.N1, AC-S07.N2).

- **Names** (headers, query and form fields, JSON keys at any depth including GraphQL variables,
  `name=value` / `"name": "value"` in text). The name is split into words (camelCase, `snake_case`,
  `kebab-case`), case-insensitive:
  - anywhere once separators are removed: `token`, `secret`, `password`, `passwd`, `passcode`,
    `apikey`, `authorization`, `cookie`, `codeverifier`, `signature`, `credential`, `accesskey`,
    `privatekey`, `assertion`, `csrf`, `xsrf`, `subscriptionkey` (so `Set-Cookie`, `x-api-key`,
    `access_token`, `X-Amz-Signature`, `X-Amz-Credential`, `client_assertion`, `X-CSRF-Token`);
  - session IDs: a word containing `sessionid` (`JSESSIONID`, `ASPSESSIONID…`) or ending in
    `sessid` (`PHPSESSID`), the words `session id` / `session key` (`session_id`, `sessionId`,
    `ASP.NET_SessionId`), and `sid` as the whole name, `X-Sid` or `connect.sid`. Not masked by
    name: a bare `session` (often an object of settings) and `…Sid` ids such as `MessageSid`;
  - `key` (a name that is `key` or ends in `-key`/`_key`/`Key`) only in query strings, form fields
    and headers (`?key=` Google API keys); JSON `key` fields (i18n, list keys) stay;
  - `code`, as an OAuth authorization code, only when the same query, fragment or form has
    `state` or `grant_type=authorization_code`, the URL path contains `callback` or `oauth`, or a
    JSON object has `grant_type: "authorization_code"`, `code_verifier` or `redirect_uri`. `state`
    itself is not masked;
  - a word that starts or ends with: `otp`, `cvv`, `cvc`, `card`, `ccnum`, `email`, `phone`,
    `mobile`, `msisdn`, `telephone`, `iban`, `account`, `aadhaar`, `passport`, `birth`, `postcode`,
    `pincode`, `zipcode`, `address`, `street`, `pwd`;
  - a whole word: `upi`, `vpa`, `pan`, `ssn`, `nin`, `dob`, `tel`, `mail`, `zip`, `addr`, `acct`,
    `pin`, `mpin`, `expiry`, `pass` (not `passenger`, `bypass`, `compass`), `sig`, `auth` (not `author`, `oauth`); or two words together: `national id`, `postal code`, `cc number`,
    `exp month`/`year`, `upi id`.
  - **Not masked:** network addresses (`ipAddress`, `remote_addr`, `macAddress`, `serverAddress`,
    any address word after `ip`, `mac`, `host`, `server`, `remote`, …); words such as `wildcard`,
    `discard`, `iphone`; and settings about personal data, where the last word is a qualifier such
    as `type`, `brand`, `status`, `verified`, `format`, `country`, `count` (`cardType`,
    `emailVerified`, `accountStatus`). Qualifiers never unmask secrets, passwords, OTPs, PINs or CVVs.
  - A matching JSON key masks its whole value, even an object or array, but only a string or
    number: `null`, booleans and empty strings stay. A phone name needs at least 6 digits in the
    value (`"mobile": "ios"` and `sec-ch-ua-mobile: ?0` stay).
  - In text, a quoted value (also `\"…\"` from JSON logged as a string) is masked whole; an
    unquoted address or postcode runs to the end of the line; other unquoted values up to the next
    space or delimiter. A value that is itself `name=value` (`set: JSESSIONID=…`) is searched again.
  - **Name/value lists:** in an object with `value`/`val`/`values`, the name is read from `name`,
    `key`, `field`, `fieldName`, `field_name` or `label` (`{"name":"password","value":"•••"}`,
    HAR headers); a 2-item `["password", "x"]` array masks its second item.
  - **Keys as data:** a JSON key or query/form name that holds an email, phone or other detectable
    value becomes `•••` (`•••#2`, … for more in the same object), and `_masked` paths use the masked
    key, so the metadata never carries the data.
  - **XML and HTML:** `<password>x</password>` (any namespace prefix) and `<input name="…" value="…">`
    (also `textarea`, `select`, `option`, `meta`, `param`, `button`; `name` or `id`) with a
    sensitive name mask the content or `value`.
- **Values** anywhere (header values, query and form values, URL path segments after decoding,
  JSON strings, plain-text and HTML bodies, console text):
  - JWTs and `Bearer …`;
  - credentials after `Authorization` or `Proxy-Authorization` in text (`: `, `=` or JSON-quoted):
    the credential after `Bearer`, `Basic`, `Token` or `ApiKey` (one token), or everything after
    `Digest` to the end of the line, is masked and the scheme stays (`Authorization: Basic •••`).
    "Basic" or "Token" elsewhere in text is left alone;
  - emails in any script (accented, Hindi, Tamil, IDN domains), `%40` and double-encoded `%2540`
    too; not file names such as `logo@2x.png`;
  - base64-encoded JSON: one `eyJ…` segment of 16+ characters (no dots, so not a JWT) is decoded;
    when it is a JSON object with anything to mask, the whole segment becomes `•••` (place
    `base64-json`, with the inner reasons);
  - UPI IDs `name@handle`, where the handle has no dot and is a known payment handle (`ok…`,
    `…bank`, `ybl`, `ibl`, `axl`, `paytm`, …), so `lodash@latest` stays;
  - card numbers: 13–19 digits with optional spaces or dashes, starting 2–6 or 8, passing Luhn;
    13 digits only with separators, so epoch-millisecond timestamps stay; not when preceded by a
    digit or `.` or followed by `.` and a digit, so amounts such as `4111111111111111.50` stay;
  - IBANs: upper-case country, 2 check digits, 11–30 more, optional spaces, passing mod-97;
  - Aadhaar: 4-4-4 digits with spaces or dashes, or 12 digits without separators, first digit 2–9,
    passing Verhoeff (owner decision P2-11);
  - PAN: `AAAAA9999A` with a valid holder-type letter in place 4;
  - phones: `+` and 8–15 digits with optional separators; or 8–12 digits in groups joined by single
    spaces or dashes or with a bracketed area code, where the last group has 3+ digits and there
    are 3+ groups or 10+ digits. So dates, times, `2023-2024`, ZIP+4, thousands such as
    `12 345 678`, UUIDs, versions and IPs (dots are not phone separators) stay. An unspaced Indian
    mobile (6–9 then 9 digits) is masked with a `+91`, `91` or `0` prefix. A bare 10-digit number
    with no name is not masked: it cannot be told from an id.
- **URLs**: user info is masked and the host stays readable (`https://•••@a.test/`, reason
  `secret`); the scheme and host are never run through the value patterns; path segments are
  decoded before matching; the query is masked field by field; the fragment is run through the
  value patterns and then masked field by field (`#id_token=•••&state=x`, `#/route?token=•••`). A
  web address inside a header value or text (`Referer: https://a.test/r?token=•••`) has its query
  and fragment masked by name too, including the first field after `?` or `#`.
- **Bodies**: JSON is parsed and masked (re-serialised compactly only when something was masked;
  numbers keep their exact text, so `12345678901234567891` and `1.50` are not changed);
  `x-www-form-urlencoded` per field (a field whose value holds detected data is masked whole);
  multipart keeps only `name (filename): N bytes` per part; any other text is masked as free text.
- **Tab titles** in `status.tabs` and `lastTabs` are masked as free text.
- Order: mask first, then cut at 1 MiB. Masking 1 MiB takes about 3–25 ms on a laptop
  (JSON ~22 ms, HTML full of links ~15 ms, logs ~14 ms, all digit groups ~16 ms; every pattern
  stays linear in the text length).

## Decisions the core must match

1. `payload` is a JSON **string** inside the envelope; verify the HMAC over it before parsing.
2. `hello`, `welcome` and `unavailable` are the only unsigned types.
3. `seq` resets to 1 per connection and per direction; replays are rejected by `seq`.
4. The secret is at least 32 bytes; the extension rejects shorter ones.
5. A single call is never split across messages: its bodies are cut further instead.
6. The extension keeps no buffer: if the connection drops mid-run, recording stops and unsent
   items are discarded. The run's buffer lives in the core (500 calls / 50 MB).
7. The secret is held in service-worker memory, not `chrome.storage.session`: the native port
   cannot outlive the worker, so a stored secret would never be reused, and every new connection
   gets a fresh `welcome`.
