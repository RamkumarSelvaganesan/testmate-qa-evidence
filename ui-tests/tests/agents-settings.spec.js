// Section L (AI apps), Settings → AI apps: spec-mcp.md L-D3 FD-1, FD-2, FD-10, FD-18..20, FD-25, FD-26
// and the D1 layout L-D3 keeps. Names come from testdata/sanitize-vectors.json (the mock never sanitises).
// ★ = must fail on the UI before section L (run against a copy of the old ui/, see the test plan).
const { test, expect } = require('@playwright/test');
const { boot, calls, startRun } = require('./helpers');
const VECTORS = require('../../testdata/sanitize-vectors.json');

const NAME = Object.fromEntries(VECTORS.clientDisplay.map((r) => [r.id, { short: r.short, full: r.full, hash4: r.hash4 || undefined, unverified: r.unverified }]));
const HELPER = NAME.plain;

async function openPane(page, scenario = {}) {
  await boot(page, scenario);
  await page.click('#open-settings');
  await page.click('#tab-agents');
  await expect(page.locator('#pane-agents')).toBeVisible();
  await expect(page.locator('#ag-last')).not.toBeEmpty(); // agents_get answered and the pane is drawn
}
const appRow = (page, name) => page.locator('#ag-apps li.item').filter({ hasText: name });

test.describe('Settings → AI apps', () => {
  test('★ the AI apps tab sits between Jira and About and loads its code on first use', async ({ page }) => {
    const loaded = [];
    page.on('request', (r) => { if (/\/agents\.js$/.test(r.url())) loaded.push(r.url()); });
    await boot(page, { agents: {} });
    await page.click('#open-settings');
    const names = await page.locator('#settings [role=tab]').allTextContents();
    expect(names.slice(-3)).toEqual(['Jira', 'AI apps', 'About']);
    expect(loaded).toEqual([]); // lazy: not part of boot
    const atBoot = (await calls(page, 'agents_get')).length; // Home's AI apps line reads it once (value review #1)
    expect(atBoot).toBeLessThanOrEqual(1);
    // Keyboard: arrows move along the tabs; selection follows focus.
    await page.click('#tab-jira');
    await page.keyboard.press('ArrowDown');
    await expect(page.locator('#tab-agents')).toBeFocused();
    await expect(page.locator('#tab-agents')).toHaveAttribute('aria-selected', 'true');
    await expect(page.locator('#pane-agents')).toBeVisible();
    await expect(page.locator('#ag-allow')).not.toBeChecked();
    expect(loaded.length).toBe(1);
    expect(await calls(page, 'agents_get')).toHaveLength(atBoot + 1);
  });

  test('the switch turns AI apps on and off; off says the apps were disconnected', async ({ page }) => {
    await openPane(page, { agents: { apps: [{ name: HELPER, connected: true }] } });
    const box = page.getByRole('checkbox', { name: 'Let AI apps use Testmate' });
    await expect(box).not.toBeChecked();
    await expect(page.locator('#ag-connect-off')).toBeVisible();
    await box.check();
    await expect(box).toBeChecked();
    expect((await calls(page, 'agents_set_allow')).map((c) => c.args)).toEqual([{ on: true }]);
    await expect(page.locator('#ag-connect-off')).toBeHidden();
    await expect(appRow(page, 'Helper App').locator('.chip')).toHaveText('● Connected now');
    // No Pause AI apps key yet: the hint says the bar button always works (ag.set.nokey, Q1).
    await expect(page.locator('#ag-nokey')).toHaveText('Set a key to pause AI apps quickly. The Pause button on the bar always works.');
    await expect(page.locator('#ag-key-line')).toHaveText('Pause AI apps key: none');
    await box.uncheck();
    await expect(page.locator('#toast')).toHaveText('AI apps are off. Connected apps were disconnected.');
    await expect(appRow(page, 'Helper App').locator('.chip')).toHaveText('Allowed');
    // The switch is no settings key: settings_set is never called for it (user-level only, FD-20).
    expect(await calls(page, 'settings_set')).toEqual([]);
  });

  test('Set key opens Capture → Hotkeys and records the Pause AI apps key (no default key)', async ({ page }) => {
    await openPane(page, { agents: { allow: true } });
    await page.click('#ag-key-change');
    await expect(page.locator('#pane-capture')).toBeVisible();
    const row = page.locator('#hk-pauseAgents');
    await expect(row.locator('.title')).toHaveText('Pause AI apps');
    await expect(page.locator('#hk-key-pauseAgents')).toHaveText('…');
    await expect(page.locator('#hk-rec-pauseAgents')).toHaveAttribute('aria-pressed', 'true');
    // It is the last of the fixed order.
    await expect(page.locator('#hotkey-list .hk-row').last()).toHaveAttribute('id', 'hk-pauseAgents');
  });

  test('a set key shows on the AI apps tab', async ({ page }) => {
    await openPane(page, { agents: { allow: true }, settings: { hotkeys: { capture: 'CmdOrCtrl+Shift+F8', region: 'CmdOrCtrl+Shift+F9', resultMenu: 'CmdOrCtrl+Shift+F10', showHideBar: 'CmdOrCtrl+Shift+F7', pauseAgents: 'CmdOrCtrl+Shift+F12' } } });
    await expect(page.locator('#ag-key-line')).toContainText(/Pause AI apps key: (⇧⌘F12|Ctrl\+Shift\+F12)/);
    await expect(page.locator('#ag-key-change')).toHaveText('Change');
    await expect(page.locator('#ag-nokey')).toBeHidden();
  });

  for (const [code, reason] of [['inUse', 'another copy of Testmate is using it'], ['noWrite', "Testmate can't write to its data folder"], ['other', 'an unexpected system error']]) {
    test(`socket error "${code}" shows a plain reason (FD-26)`, async ({ page }) => {
      await openPane(page, { agents: { allow: true, sockErr: code } });
      await expect(page.locator('#ag-sockerr')).toHaveText(`Couldn't open the connection for AI apps: ${reason}. Turn it off and on again.`);
      await expect(page.locator('#ag-sockerr')).toHaveAttribute('role', 'alert');
    });
  }

  test('no socket error while the switch is off', async ({ page }) => {
    await openPane(page, { agents: { allow: false, sockErr: 'inUse' } });
    await expect(page.locator('#ag-sockerr')).toBeHidden();
  });

  test('the app list is empty until an app asks and is allowed', async ({ page }) => {
    await openPane(page, { agents: {} });
    await expect(page.locator('#ag-apps')).toHaveText('No apps yet. An app is added the first time it asks and you allow it.');
  });

  test('rows show state in words, and a Not allowed app can be allowed', async ({ page }) => {
    await openPane(page, { agents: { allow: true, apps: [{ name: HELPER, connected: true }, { name: NAME['not-reserved-inside'], state: 'denied', lastUsed: null }, { name: NAME['reserved-allow'] }] } });
    await expect(page.locator('#ag-apps li.item')).toHaveCount(3);
    await expect(appRow(page, 'Helper App').locator('.chip')).toHaveText('● Connected now');
    const denied = appRow(page, 'My Testmate helper');
    await expect(denied.locator('.chip')).toHaveText('Not allowed');
    await expect(denied).toContainText('Last used never');
    // S-4 / FD-2: a name that starts with a button word is marked unverified, and always quoted.
    await expect(appRow(page, 'Allow this app')).toContainText('“Allow this app” (unverified)');
    await expect(page.locator('#ag-apps-note')).toHaveText("Names are what each app says about itself. They don't prove which app it is.");
    await denied.getByRole('button', { name: 'Allow “My Testmate helper”' }).click();
    await expect(denied.locator('.chip')).toHaveText('Allowed');
    await expect(denied.getByRole('button', { name: /^Remove/ })).toBeFocused();
    expect((await calls(page, 'agents_app_allow')).length).toBe(1);
  });

  test('FD-2: an XSS name renders as text, a long name is cut with the whole name in the tooltip, look-alikes get #hash', async ({ page }) => {
    const dialogs = [];
    page.on('dialog', (d) => { dialogs.push(d.message()); d.dismiss(); });
    await openPane(page, { agents: { allow: true, apps: [{ name: NAME.xss }, { name: NAME['len-41'] }, { name: NAME['lookalike-accent'] }, { name: NAME['lookalike-accent-other'] }] } });
    await expect(page.locator('#ag-apps img')).toHaveCount(0);
    await expect(page.locator('#ag-apps')).toContainText('“<img src=x onerror=alert(1)>”');
    const long = page.locator('#ag-apps .ag-name').nth(1);
    await expect(long).toHaveText(`“${'A'.repeat(39)}…”`);
    await expect(long).toHaveAttribute('title', `“${NAME['len-41'].full}”`);
    await expect(page.locator('#ag-apps')).toContainText('“H?lper” #c194');
    await expect(page.locator('#ag-apps')).toContainText('“H?lper” #f653');
    expect(dialogs).toEqual([]);
  });

  test('FD-19: Remove on a row that is not connected goes at once with an 8 s Undo', async ({ page }) => {
    await openPane(page, { agents: { allow: true, apps: [{ name: HELPER }, { name: NAME['not-reserved-inside'] }] } });
    await appRow(page, 'Helper App').getByRole('button', { name: 'Remove “Helper App”' }).click();
    await expect(appRow(page, 'Helper App')).toHaveCount(0);
    await expect(page.locator('#toast')).toContainText('Removed “Helper App”. Testmate will ask you again next time it connects.');
    // Focus moves to the next row's Remove.
    await expect(appRow(page, 'My Testmate helper').getByRole('button', { name: /^Remove/ })).toBeFocused();
    await page.locator('#toast').getByRole('button', { name: /^Undo/ }).click();
    await expect(appRow(page, 'Helper App')).toHaveCount(1);
    expect((await calls(page, 'agents_app_undo')).length).toBe(1);
  });

  test('FD-19: Remove on a connected row asks first, with focus on Cancel; Esc keeps it', async ({ page }) => {
    await openPane(page, { agents: { allow: true, apps: [{ name: HELPER, connected: true }] } });
    const row = appRow(page, 'Helper App');
    await row.getByRole('button', { name: 'Remove “Helper App”' }).click();
    await expect(row.locator('.del-confirm')).toContainText('Remove “Helper App”? It stops controlling this run now.');
    await expect(row.getByRole('button', { name: 'Cancel' })).toBeFocused();
    expect(await calls(page, 'agents_app_remove')).toEqual([]);
    await page.keyboard.press('Escape');
    await expect(row.locator('.del-confirm')).toHaveCount(0);
    await expect(row.getByRole('button', { name: 'Remove “Helper App”' })).toBeFocused();
    await expect(page.locator('#settings')).toBeVisible(); // Esc closed the confirm, not Settings
    await row.getByRole('button', { name: 'Remove “Helper App”' }).click();
    await row.getByRole('button', { name: 'Remove “Helper App” now' }).click();
    await expect(page.locator('#ag-apps')).toHaveText('No apps yet. An app is added the first time it asks and you allow it.');
    await expect(page.locator('#toast')).toContainText('Removed “Helper App”.');
    await expect(page.locator('#toast').getByRole('button', { name: /Undo/ })).toHaveCount(0);
  });

  test('FD-18: the paused banner resumes; Pause AI apps pauses at once', async ({ page }) => {
    await openPane(page, { agents: { allow: true, paused: true } });
    await expect(page.locator('#ag-paused')).toContainText("AI apps are paused. They can't read or change anything until you resume.");
    await page.getByRole('button', { name: 'Resume AI apps' }).click();
    await expect(page.locator('#ag-paused')).toBeHidden();
    await expect(page.locator('#toast')).toHaveText('AI apps resumed.');
    await page.getByRole('button', { name: 'Pause AI apps' }).click();
    await expect(page.locator('#ag-paused')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Resume AI apps' })).toBeFocused();
    expect((await calls(page)).filter((c) => /^agents_(pause|resume)$/.test(c.cmd)).map((c) => c.cmd)).toEqual(['agents_resume', 'agents_pause']);
  });

  test('FD-10: after 3 Don\'t allow, Ask about new apps again clears the stop', async ({ page }) => {
    await openPane(page, { agents: { allow: true, rotationStopped: true } });
    await expect(page.locator('#ag-stopped')).toContainText('Testmate stopped asking about new AI apps because you said no 3 times in 10 minutes.');
    await page.getByRole('button', { name: 'Ask about new apps again' }).click();
    await expect(page.locator('#ag-stopped')).toBeHidden();
    expect((await calls(page, 'agents_ask_again')).length).toBe(1);
  });

  test('the last connection line, or none yet', async ({ page }) => {
    await openPane(page, { agents: { allow: true, lastConnection: { name: HELPER, at: '19 Dec 2026, 09:12' } } });
    await expect(page.locator('#ag-last')).toHaveText('Last connection: “Helper App”, 19 Dec 2026, 09:12.');
    await expect(page.locator('#ag-tip')).toHaveText('To check, ask your AI app: "What is Testmate\'s status?"');
  });
});

test.describe('Settings → AI apps: setup (FD-25)', () => {
  // The setup paths follow the platform (Q2-7); these tests read the Mac form unless one forces Windows.
  test.beforeEach(async ({ page }) => {
    await page.addInitScript(() => {
      Object.defineProperty(navigator, 'userAgentData', { get: () => ({ platform: 'macOS', mobile: false, brands: [] }), configurable: true });
      Object.defineProperty(navigator, 'platform', { get: () => 'MacIntel', configurable: true });
    });
  });
  test('one row per app; Copy uses agents_setup_text and says where to paste', async ({ page }) => {
    await openPane(page, { agents: { allow: true } });
    for (const app of ['Claude Desktop', 'Claude Code', 'VS Code', 'Cursor']) {
      await expect(page.locator('#ag-setup li').filter({ hasText: app }).first()).toBeVisible();
    }
    await expect(page.locator('#ag-setup')).toContainText("ChatGPT can't connect to apps on your computer yet.");
    await page.getByRole('button', { name: 'Copy JSON: setup for VS Code' }).click();
    await expect(page.locator('#ag-connect-msg')).toHaveText('Copied. Paste it into ~/.copilot/mcp-config.json, then start a new chat (or restart VS Code). Ask it: “What is Testmate\'s status?”');
    const vs = await page.evaluate(() => window.__MOCK_CLIPBOARD__);
    expect(JSON.parse(vs).mcpServers.testmate).toEqual({ type: 'stdio', command: expect.any(String), args: ['--mcp'], tools: ['*'] });
    await page.getByRole('button', { name: 'Copy command: setup for Claude Code' }).click();
    await expect(page.locator('#ag-connect-msg')).toHaveText('Copied. Run it in a terminal, then start a new Claude Code session. Ask it: “What is Testmate\'s status?”');
    expect(await page.evaluate(() => window.__MOCK_CLIPBOARD__)).toMatch(/^claude mcp add --scope user testmate -- ".*" --mcp$/);
    await page.getByRole('button', { name: 'Copy JSON: setup for Cursor' }).click();
    await expect(page.locator('#ag-connect-msg')).toHaveText('Copied. Paste it into ~/.cursor/mcp.json. Cursor loads it; if Testmate doesn\'t show, restart Cursor. Ask it: “What is Testmate\'s status?”');
    await page.getByRole('button', { name: 'Copy JSON: setup for Claude Desktop' }).click();
    expect(JSON.parse(await page.evaluate(() => window.__MOCK_CLIPBOARD__)).mcpServers.testmate.args).toEqual(['--mcp']);
    expect((await calls(page, 'agents_setup_text')).map((c) => c.args.app)).toEqual(['vscode', 'claudeCode', 'cursor', 'claudeDesktop']);
    await expect(page.locator('#ag-copy-warn')).toHaveText("This contains the path to Testmate on this computer. Don't commit it to a shared project.");
  });

  test('★ QA P7 Q2-7: on Windows every setup path is %USERPROFILE%\\… with backslashes, never ~/', async ({ page }) => {
    await page.addInitScript(() => {
      Object.defineProperty(navigator, 'userAgentData', { get: () => ({ platform: 'Windows', mobile: false, brands: [] }), configurable: true });
      Object.defineProperty(navigator, 'platform', { get: () => 'Win32', configurable: true });
    });
    await openPane(page, { agents: { allow: true }, platform: 'win' });
    const setup = page.locator('#ag-setup');
    for (const f of ['%USERPROFILE%\\.copilot\\mcp-config.json', '%USERPROFILE%\\.cursor\\mcp.json', '%USERPROFILE%\\.codex\\config.toml', '%USERPROFILE%\\.gemini\\settings.json']) {
      await expect(setup.locator('code', { hasText: f })).toHaveCount(1);
    }
    await expect(setup).not.toContainText('~/');
    await page.getByRole('button', { name: 'Copy JSON: setup for VS Code' }).click();
    await expect(page.locator('#ag-connect-msg')).toHaveText('Copied. Paste it into %USERPROFILE%\\.copilot\\mcp-config.json, then start a new chat (or restart VS Code). Ask it: “What is Testmate\'s status?”');
    await page.getByRole('button', { name: 'Copy TOML: setup for Codex' }).click();
    await expect(page.locator('#ag-connect-msg')).toHaveText('Copied. Paste it into %USERPROFILE%\\.codex\\config.toml, then restart Codex. Ask it: “What is Testmate\'s status?”');
  });

  test('on a Mac the setup paths stay ~/…', async ({ page }) => {
    await page.addInitScript(() => {
      Object.defineProperty(navigator, 'userAgentData', { get: () => ({ platform: 'macOS', mobile: false, brands: [] }), configurable: true });
      Object.defineProperty(navigator, 'platform', { get: () => 'MacIntel', configurable: true });
    });
    await openPane(page, { agents: { allow: true } });
    await expect(page.locator('#ag-setup code', { hasText: '~/.cursor/mcp.json' })).toHaveCount(1);
    await expect(page.locator('#ag-setup')).not.toContainText('%USERPROFILE%');
  });

  test('★ value review #3: after Copy the tester is told to restart the app (or start a new session) and what to ask', async ({ page }) => {
    await openPane(page, { agents: { allow: true } });
    for (const [btn, text] of [
      ['Copy JSON: setup for Claude Desktop', 'Copied. Paste it into claude_desktop_config.json, then restart Claude Desktop. Ask it: “What is Testmate\'s status?”'],
      ['Copy TOML: setup for Codex', 'Copied. Paste it into ~/.codex/config.toml, then restart Codex. Ask it: “What is Testmate\'s status?”'],
      ['Copy JSON: setup for Gemini CLI', 'Copied. Paste it into ~/.gemini/settings.json, then restart Gemini CLI. Ask it: “What is Testmate\'s status?”'],
    ]) {
      await page.getByRole('button', { name: btn }).click();
      await expect(page.locator('#ag-connect-msg')).toHaveText(text);
    }
  });

  test('★ value review #4: Add to VS Code and Add to Cursor ask the app to install it, and say what to do next', async ({ page }) => {
    await openPane(page, { agents: { allow: true } });
    await page.getByRole('button', { name: 'Add to VS Code: setup for VS Code' }).click();
    await expect(page.locator('#ag-connect-msg')).toHaveText('VS Code is opening. Check what it shows, then choose Install. Ask it: “What is Testmate\'s status?”');
    await page.getByRole('button', { name: 'Add to Cursor: setup for Cursor' }).click();
    await expect(page.locator('#ag-connect-msg')).toHaveText('Cursor is opening. Check what it shows, then choose Install. Ask it: “What is Testmate\'s status?”');
    expect((await calls(page, 'agents_install_link')).map((c) => c.args.app)).toEqual(['vscode', 'cursor']);
    // Only the two apps that have an install link get the button.
    await expect(page.locator('#ag-setup button[data-kind="install"]')).toHaveCount(2);
    // Nothing is copied by an install.
    expect(await page.evaluate(() => window.__MOCK_CLIPBOARD__ ?? null)).toBeNull();
  });

  test('value review #4: an install link that does not open says why and points to Copy JSON', async ({ page }) => {
    await openPane(page, { agents: { allow: true, installFails: 'it may not be installed' } });
    const add = page.getByRole('button', { name: 'Add to Cursor: setup for Cursor' });
    await add.click();
    await expect(page.locator('#ag-connect-msg')).toHaveText("Couldn't open Cursor: it may not be installed. Use Copy JSON.");
    await expect(add).toBeEnabled();
  });

  test('setup is shown while the switch is off, with the hint to turn it on', async ({ page }) => {
    await openPane(page, { agents: { allow: false } });
    await expect(page.locator('#ag-connect-off')).toHaveText('Turn on "Let AI apps use Testmate" above before an app can connect.');
    await expect(page.getByRole('button', { name: 'Copy JSON: setup for VS Code' })).toBeEnabled();
  });

  test('a refused clipboard shows the setup selected in a box (ag.copy.fail)', async ({ page }) => {
    await openPane(page, { agents: { allow: true, copyFails: true } });
    await page.getByRole('button', { name: 'Copy JSON: setup for VS Code' }).click();
    await expect(page.locator('#ag-fallback')).toBeVisible();
    await expect(page.locator('#ag-fallback-label')).toHaveText("Couldn't copy. The setup is selected below: press ⌘C / Ctrl+C.");
    const box = page.locator('#ag-fallback-text');
    await expect(box).toBeFocused();
    await expect(box).toHaveAttribute('readonly', '');
    const sel = await box.evaluate((t) => t.value.slice(t.selectionStart, t.selectionEnd));
    expect(sel).toContain('"--mcp"');
    expect(sel.length).toBe((await box.inputValue()).length);
    // Value review #3: what to do next is said here too.
    await expect(page.locator('#ag-connect-msg')).toHaveText('Paste it into ~/.copilot/mcp-config.json, then start a new chat (or restart VS Code). Ask it: “What is Testmate\'s status?”');
  });

  test('translocated: every setup button is off and points to the reason', async ({ page }) => {
    await openPane(page, { agents: { allow: true, translocated: true } });
    await expect(page.locator('#ag-transloc')).toHaveText('Copy is off: Testmate is running from Downloads or a disk image. Move it to Applications, then open it again.');
    const btns = page.locator('#ag-setup button');
    expect(await btns.count()).toBe(9);
    for (const b of await btns.all()) {
      await expect(b).toBeDisabled();
      await expect(b).toHaveAttribute('aria-describedby', 'ag-transloc');
    }
  });

  test('.mcpb is off at a non-standard path', async ({ page }) => {
    await openPane(page, { agents: { allow: true, nonstdPath: true } });
    const mcpb = page.getByRole('button', { name: 'Save .mcpb file…: setup for Claude Desktop' });
    await expect(mcpb).toBeDisabled();
    await expect(mcpb).toHaveAccessibleDescription("Testmate can't make this file on this computer. Use Copy JSON.");
    await expect(page.getByRole('button', { name: 'Copy JSON: setup for Claude Desktop' })).toBeEnabled();
  });

  test('.mcpb saved, and a failed save', async ({ page }) => {
    await openPane(page, { agents: { allow: true } });
    await page.getByRole('button', { name: 'Save .mcpb file…: setup for Claude Desktop' }).click();
    await expect(page.locator('#ag-connect-msg')).toHaveText('Saved. Open the file to add Testmate to Claude Desktop. Ask it: “What is Testmate\'s status?”');
    expect((await calls(page, 'agents_save_mcpb')).length).toBe(1);
  });

  test('.mcpb fails with a reason', async ({ page }) => {
    await openPane(page, { agents: { allow: true, mcpbFails: 'the folder is read-only' } });
    await page.getByRole('button', { name: 'Save .mcpb file…: setup for Claude Desktop' }).click();
    await expect(page.locator('#ag-connect-msg')).toHaveText("Couldn't save the file: the folder is read-only. Choose another folder, or use Copy JSON.");
  });
});

test.describe('FD-1 words and FD-18 key', () => {
  // FD-1: the UI never says client or MCP (except the literal VS Code command). "connection" appears only in
  // the three FINAL strings that use it (ag.set.risk, ag.set.sockerr, ag.connect.last): a spec contradiction
  // reported to the spec owner; the copy table wins.
  const ALLOWED_CONNECTION = [/could also use this connection/, /Couldn't open the connection for AI apps/, /Last connection:/];
  function checkWords(text) {
    const t = text.replace(/MCP: Open User Configuration/g, '').replace(/\bmcp\.json\b|\.mcpb\b/g, '');
    expect(t).not.toMatch(/\bclients?\b/i);
    expect(t).not.toMatch(/\bMCP\b/);
    const lines = text.split(/(?<=[.!?])\s+/).filter((l) => /connection/i.test(l));
    for (const l of lines) expect(ALLOWED_CONNECTION.some((re) => re.test(l)), l).toBe(true);
  }

  test('FD-1: no client, MCP or stray connection words in Settings or on the bar', async ({ page }) => {
    await openPane(page, { agents: { allow: true, sockErr: 'inUse', paused: true, rotationStopped: true, lastConnection: { name: HELPER, at: '09:12' }, apps: [{ name: HELPER, connected: true }, { name: NAME['not-reserved-inside'], state: 'denied' }] }, agentResults: [{ step: 1, client: HELPER }] });
    checkWords(await page.locator('#pane-agents').textContent());
    await page.click('#settings-back');
    await startRun(page);
    checkWords(await page.locator('#bar').textContent());
  });

  test('FD-18: the Pause AI apps key pauses at once from Home, and says so when already paused', async ({ page }) => {
    await boot(page, { agents: { allow: true } });
    await page.waitForFunction(() => (window.__MOCK_LISTENERS__().hotkey ?? 0) > 0);
    await page.evaluate(() => window.__MOCK_HOTKEY__('pauseAgents'));
    await expect(page.locator('#toast')).toHaveText('AI apps paused.');
    // Rust paused (PO 3): the UI never calls agents_pause for the key.
    expect((await calls(page, 'agents_pause')).length).toBe(0);
    await page.evaluate(() => window.__MOCK_HOTKEY__('pauseAgents'));
    await expect(page.locator('#toast')).toHaveText('AI apps are already paused. Resume from the bar or Settings.');
    expect((await calls(page, 'agents_pause')).length).toBe(0);
  });
});

test.describe('light and dark', () => {
  for (const theme of ['light', 'dark']) {
    test(`notes and chips keep AA contrast (${theme})`, async ({ page }) => {
      await openPane(page, { settings: { theme }, agents: { allow: true, paused: true, sockErr: 'other', apps: [{ name: HELPER, connected: true }, { name: NAME['not-reserved-inside'], state: 'denied' }] } });
      const ratio = (sel) => page.locator(sel).evaluate((el) => {
        const rgb = (c) => c.match(/\d+(\.\d+)?/g).slice(0, 3).map(Number);
        const lum = ([r, g, b]) => { const f = (v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }; return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b); };
        let bgEl = el;
        let bg = getComputedStyle(bgEl).backgroundColor;
        while (/rgba\(0, 0, 0, 0\)|transparent/.test(bg) && bgEl.parentElement) { bgEl = bgEl.parentElement; bg = getComputedStyle(bgEl).backgroundColor; }
        const a = lum(rgb(getComputedStyle(el).color));
        const b = lum(rgb(bg));
        return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
      });
      for (const sel of ['#ag-paused', '#ag-sockerr', '#ag-risk', '#ag-apps li:nth-child(1) .chip', '#ag-apps li:nth-child(2) .chip', '#ag-apps-note']) {
        expect(await ratio(sel), sel).toBeGreaterThanOrEqual(4.5);
      }
    });
  }
});

test.describe('Home: the AI apps line (value review #1)', () => {
  const line = (page) => page.locator('#home-ag');
  test('nothing on Home while AI apps are off', async ({ page }) => {
    await boot(page, { agents: { allow: false, apps: [{ name: HELPER, connected: false }] } });
    await expect(page.locator('#recent')).toBeVisible();
    await expect(line(page)).toBeHidden();
  });

  test('★ on: says so and who is connected; Pause and Resume work from Home with focus kept', async ({ page }) => {
    await boot(page, { agents: { allow: true, apps: [{ name: HELPER, connected: true }] } });
    await expect(page.locator('#home-ag-text')).toHaveText('● AI apps on · “Helper App” connected');
    await page.getByRole('button', { name: 'Pause AI apps' }).click();
    await expect(page.locator('#home-ag-text')).toHaveText("‖ AI apps paused. They can't read or change anything until you resume.");
    await expect(page.getByRole('button', { name: 'Resume AI apps' })).toBeFocused();
    await expect(page.locator('#toast')).toHaveText('AI apps paused.');
    await page.getByRole('button', { name: 'Resume AI apps' }).click();
    await expect(page.locator('#home-ag-text')).toHaveText('● AI apps on · “Helper App” connected');
    await expect(page.getByRole('button', { name: 'Pause AI apps' })).toBeFocused();
    expect((await calls(page)).filter((c) => /^agents_(pause|resume)$/.test(c.cmd)).map((c) => c.cmd)).toEqual(['agents_pause', 'agents_resume']);
  });

  test('it follows ag-state: none, then one, then two connected; a paused start shows Resume', async ({ page }) => {
    await boot(page, { agents: { allow: true } });
    await page.waitForFunction(() => (window.__MOCK_LISTENERS__()['ag-state'] ?? 0) > 0);
    await expect(page.locator('#home-ag-text')).toHaveText('● AI apps on · No AI app connected');
    await page.evaluate((c) => window.__MOCK_AGENT__.connect(c), HELPER);
    await expect(page.locator('#home-ag-text')).toHaveText('● AI apps on · “Helper App” connected');
    await page.evaluate((c) => window.__MOCK_AGENT__.connect(c), NAME['not-reserved-inside']);
    await expect(page.locator('#home-ag-text')).toHaveText('● AI apps on · “Helper App” and 1 more connected');
    await page.evaluate(() => window.__MOCK_HOTKEY__('pauseAgents'));
    await expect(page.getByRole('button', { name: 'Resume AI apps' })).toBeVisible();
  });

  test('turned off in Settings, the line is gone when the tester is back on Home; it never shows on the bar', async ({ page }) => {
    await openPane(page, { agents: { allow: true } });
    await page.click('#ag-allow');
    await expect(page.locator('#ag-allow')).not.toBeChecked();
    await page.click('#settings-back');
    await expect(page.locator('#recent')).toBeVisible();
    await expect(line(page)).toBeHidden();
    await page.click('#open-settings');
    await page.click('#tab-agents');
    await page.click('#ag-allow');
    await page.click('#settings-back');
    await expect(line(page)).toBeVisible();
    await startRun(page);
    await expect(line(page)).toBeHidden();
  });
});
