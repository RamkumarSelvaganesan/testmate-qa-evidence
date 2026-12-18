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
{ "protocol": 1, "extensionId": "cbjepbfkmfpmphabpaohheklpgohmlfa", "extensionVersion": "0.1.0",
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
  "calls": 12, "console": 1 }
```

| Field | Values |
| --- | --- |
| `state` | `recording` or `idle` |
| `runId` | the run, or `null` before any run |
| `reason` | `null`, or why the state changed: `attached` (a tab was added), `target_closed`, `runEnded`, `stoppedByUser` (popup button or the browser's debugging bar), `tabClosed`, `replaced` (a new `runStarted`), `appRestarted`, `disconnected`, `noTab`, `attachFailed` |
| `error` | message for `attachFailed` (for example DevTools blocked by policy), else `null` |
| `since` | when recording of this run started, ms epoch |
| `tabs` | tabs recorded now; the first is the tab under test; URLs are masked |
| `calls`, `console` | counts sent for this run |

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
  "_masked": ["url:api_key", "request.headers:Authorization", "request.body:$.card"]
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
| `_masked` | every masked place, `<where>:<name or JSON path>`. `where` is `url`, `redirect`, `request.headers`, `request.body`, `response.headers` or `response.body`. JSON paths look like `$.user.cards[0].cvv`. Multipart bodies give `multipart` |

### `console` (batch)

```json
{ "runId": "run-1", "entries": [{ "tabId": 412, "level": "error", "source": "console",
  "text": "checkout failed password=•••", "textTruncated": false, "url": "https://shop.test/app.js",
  "line": 120, "at": 1766131925301, "_masked": ["text:password"] }] }
```

`level` is `error` or `warning`. `source` is `console`, `exception`, or the CDP `Log` source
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

Masked values become `"•••"` and are listed in `_masked`.

- **Names** (headers, query and form fields, multipart parts, JSON keys at any depth, `name=value`
  in text): any name containing `token`, `secret`, `password`, `apikey`, `authorization` or
  `cookie` once separators are removed (so `Set-Cookie`, `x-api-key`, `access_token`), and any
  word of the name that starts or ends with `otp`, `card`, `cvv` or `cvc` (`otpCode`,
  `card_number`, `creditcard`; not `footprint`). A JSON key that matches masks its whole value,
  even an object or array; `null` stays `null`.
- **Values** anywhere: JWTs, `Bearer …` and Luhn-valid 14–19 digit card numbers.
- **Bodies**: JSON is parsed and masked (re-serialised compactly only when something was masked);
  `x-www-form-urlencoded` per field; multipart keeps only `name (filename): N bytes` per part;
  any other text is masked as free text.
- Order: mask first, then cut at 1 MiB.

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
