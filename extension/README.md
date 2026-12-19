# Testmate QA Evidence companion extension

Chrome/Edge Manifest V3 extension for API and console evidence (PRD section F, spec
`docs/dev/spec-bar-and-review-edit.md` section I). Plain ES modules, no build step and no
third-party libraries. Testers install it with [INSTALL.md](INSTALL.md).

**Extension ID:** `cbjepbfkmfpmphabpaohheklpgohmlfa`. It comes from the fixed `key` in
`manifest.json`, so it is the same on every machine and goes in the native host's
`allowed_origins` (`chrome-extension://cbjepbfkmfpmphabpaohheklpgohmlfa/`). Do not change the
key: a new key means a new ID, and existing installs stop connecting. The private half of the key
was not kept; it is only needed to pack a `.crx`, which this project does not do.

**Version:** **0.1.2** (`manifest.json` → `version`). The app compares the bundled copy with the installed
folder, and the extension reports it in `hello.extensionVersion`. When an app update replaces an
older copy, Settings → API evidence shows "Extension updated — click Reload on chrome://extensions
(or edge://extensions)"; the tester clicks Reload on the extension's card.

| Version | Changes |
| --- | --- |
| 0.1.2 | F11 review fixes: masking of URLs inside text and headers (first `?param`), URL fragments, escaped JSON, session IDs, OAuth codes, signed links and credential names, name/value lists, personal data in keys, base64 JSON, Unicode emails, XML/HTML form fields, unspaced Aadhaar and +91 mobiles; masked tab titles; exact numbers in masked JSON; `status.stopped`/`stoppedAt`/`lastTabs`/`tabChosenBy`; popup **Record this tab** and a stopped warning; console `id`/`suggested` |
| 0.1.1 | Personal-data masking (UPI IDs, IBANs, account numbers, PAN, Aadhaar, emails, phones, addresses, postcodes, dates of birth; stricter card rules); `_maskedReasons` on every call and console entry; credentials after `Authorization` in text; URL user info |
| 0.1.0 | First version: debugger recording, masking of secrets, OTP, card and CVV values, native-messaging handshake with no pairing code |

**Masking** happens in the extension before anything is sent; rules in `mask.js`, documented in
[PROTOCOL.md](PROTOCOL.md#masking-done-in-the-extension-before-sending).

## Files

| File | Role |
| --- | --- |
| `background.js` | Service worker: native connection, handshake, run start and end, popup state |
| `recorder.js` | `chrome.debugger` attach (tab, auto-attached frames and workers, tabs opened from it) and CDP events |
| `calls.js` | Recorded call → wire call: mask, cut bodies at 1 MB, fit one message |
| `mask.js` | Pure masking of secrets and personal data in headers, URL, form, multipart, JSON at any depth, free text |
| `protocol.js` | Envelope, HMAC-SHA256 signing and checking, UTF-8 sizes, batching |
| `transport.js` | Native messaging port, and the in-memory loopback used by the e2e test |
| `popup.*` | Connection state, tab under test, counts, Stop recording, **Record this tab**, why recording stopped |
| `PROTOCOL.md` | Message schema shared with `crates/testmate-nm-host` |
| `test/pii-corpus.json` | Synthetic secrets and personal data (and false positives that must stay) for the masking tests |

## Tests

```sh
cd extension && node --test                           # 53 unit tests: masking, personal-data corpus, HMAC, batching, sizes, service worker (fake chrome)
cd ui-tests && npx playwright test tests/extension    # e2e: Chromium with the unpacked extension
```

The e2e has no native host, so it uses a test hook: in unpacked builds (no `update_url` in the
manifest) the service worker exposes `self.testmate` with `useLoopback()`, `deliver(message)` and
`takeSent()`. Self-installed copies are unpacked too, so the hook is present there, but only code
running inside the service worker (DevTools on the worker, or the test) can reach it.
