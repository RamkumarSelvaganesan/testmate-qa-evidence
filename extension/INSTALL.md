# Install the Testmate QA Evidence browser extension

The extension records the API calls and console errors of the tab you are testing, so you can
attach them to a failed step. It is free and you install it yourself. It works in Google Chrome
and Microsoft Edge on macOS and Windows.

## 1. Get the extension folder

In Testmate QA Evidence, open **Settings → API evidence** and click **Install browser extension**.
The app copies the extension to this folder (the path never changes, even after an app update):

| System  | Folder                                                |
| ------- | ----------------------------------------------------- |
| macOS   | `~/Testmate QA Evidence/Browser extension`            |
| Windows | `%USERPROFILE%\Testmate QA Evidence\Browser extension` |

## 2. Load it in your browser

1. Open the extensions page:
   - Chrome: type `chrome://extensions` in the address bar.
   - Edge: type `edge://extensions` in the address bar.
2. Turn on **Developer mode** (top right in Chrome, left side in Edge).
3. Click **Load unpacked** and pick the folder from step 1.
4. Pin the extension: click the puzzle-piece icon in the toolbar, then the pin next to
   **Testmate QA Evidence**.

Click the extension's icon. It shows **Connected to Testmate QA Evidence** when the app is
running. You do not need to type a code: the extension and the app connect on their own.

## 3. After an app update

When the app updates the extension, Settings → API evidence shows **Extension updated — click
Reload on chrome://extensions (or edge://extensions)**. Open the extensions page and click the
**Reload** arrow on the Testmate QA Evidence card. Your settings and the connection stay as they
were. The card shows the version; this app bundles version **0.1.2**.

## If it says "not running or not installed"

- Open Testmate QA Evidence. The extension connects within a few seconds.
- If the app is open, click **Install browser extension** in Settings → API evidence again, then
  click **Try again** in the extension.
- Chrome and Edge show a "started debugging this browser" bar while a run records. This is
  expected. Closing the bar stops recording for that run.

## For IT

- Loading an unpacked extension needs Developer mode. The policies `DeveloperToolsAvailability`
  (value 2 blocks it) and `ExtensionInstallBlocklist` can prevent this.
- To allow it, either permit Developer mode for testers, or add the extension ID
  `cbjepbfkmfpmphabpaohheklpgohmlfa` to `ExtensionInstallAllowlist`. You can also force-install it
  by policy (`ExtensionSettings`) from the folder above.
- The extension talks only to the Testmate QA Evidence app on the same computer, through the
  browser's native messaging. It sends nothing to the internet. Passwords, tokens, cookies,
  card numbers and personal data (emails, phones, addresses, UPI IDs, IBANs, account numbers,
  PAN, Aadhaar) are masked inside the browser before anything reaches the app.
