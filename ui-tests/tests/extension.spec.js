// E2E for the companion extension (spec I3, I5): Chromium loads extension/ unpacked, the test
// stands in for the native host through the extension's test hook, and a local page makes the calls.
const { test, expect, chromium } = require('@playwright/test');
const crypto = require('crypto');
const fs = require('fs');
const http = require('http');
const path = require('path');
// The version the bundled extension reports: always the one in its manifest.
const EXT_VERSION = JSON.parse(fs.readFileSync(path.join(__dirname, '..', '..', 'extension', 'manifest.json'), 'utf8')).version;

const EXTENSION_DIR = path.resolve(__dirname, '..', '..', 'extension');
const EXTENSION_ID = 'cbjepbfkmfpmphabpaohheklpgohmlfa';
const FIXTURE = fs.readFileSync(path.resolve(__dirname, '..', 'fixtures', 'extension-page.html'));
const MASK = '•••';
const MAX_MESSAGE_BYTES = 1024 * 1024;

function startFixtureServer() {
  const server = http.createServer((req, res) => {
    const { pathname } = new URL(req.url, 'http://x');
    req.resume();
    if (pathname === '/api/ok') {
      res.writeHead(200, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ ok: true, session: { accessToken: 'fixture-response-token' } }));
    } else if (pathname === '/api/fail') {
      res.writeHead(500, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ error: 'boom' }));
    } else {
      res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
      res.end(FIXTURE);
    }
  });
  return new Promise((resolve) => server.listen(0, '127.0.0.1', () => resolve(server)));
}

/** Plays the native host: signs with Node's crypto, independent of the extension's WebCrypto code. */
class FakeHost {
  constructor(worker) {
    this.worker = worker;
    this.secret = crypto.randomBytes(32).toString('base64');
    this.seq = 0;
    this.received = [];
  }

  envelope(type, payload, secret = this.secret) {
    const message = { v: 1, type, seq: ++this.seq, ts: Date.now(), payload: JSON.stringify(payload) };
    if (secret) message.mac = this.mac(message, secret);
    return message;
  }

  mac(message, secret = this.secret) {
    const input = `${message.v}\n${message.type}\n${message.seq}\n${message.ts}\n${message.payload}`;
    return crypto.createHmac('sha256', Buffer.from(secret, 'base64')).update(input).digest('base64');
  }

  deliver(message) {
    return this.worker.evaluate((m) => self.testmate.deliver(m), message);
  }

  async collect() {
    this.received.push(...(await this.worker.evaluate(() => self.testmate.takeSent())));
    return this.received;
  }

  async waitFor(predicate) {
    let found;
    await expect
      .poll(async () => {
        found = (await this.collect()).find((m) => predicate(m, JSON.parse(m.payload)));
        return Boolean(found);
      })
      .toBe(true);
    return { ...found, body: JSON.parse(found.payload) };
  }

  of(type) {
    return this.received.filter((m) => m.type === type).map((m) => JSON.parse(m.payload));
  }
}

async function launch() {
  const context = await chromium.launchPersistentContext('', {
    channel: 'chromium',
    headless: true,
    args: [`--disable-extensions-except=${EXTENSION_DIR}`, `--load-extension=${EXTENSION_DIR}`],
  });
  const worker = context.serviceWorkers()[0] ?? (await context.waitForEvent('serviceworker'));
  return { context, worker };
}

const tabIdOf = (worker, url) =>
  worker.evaluate(async (u) => (await chrome.tabs.query({})).find((t) => t.url === u)?.id, url);

// Playwright itself is a debugger client, so "attached" in getTargets() is no use here; a second
// attach by this extension fails only while the extension still holds the tab.
const extensionHoldsTab = (worker, tabId) =>
  worker.evaluate(async (id) => {
    try {
      await chrome.debugger.attach({ tabId: id }, '1.3');
    } catch {
      return true;
    }
    await chrome.debugger.detach({ tabId: id });
    return false;
  }, tabId);

let server;
let base;

test.beforeAll(async () => {
  server = await startFixtureServer();
  base = `http://127.0.0.1:${server.address().port}`;
});

test.afterAll(() => new Promise((resolve) => server.close(resolve)));

test.describe('companion extension', () => {
  let context;
  let worker;
  let host;
  let page;

  test.beforeEach(async () => {
    ({ context, worker } = await launch());
    host = new FakeHost(worker);
    page = await context.newPage();
    await page.goto(`${base}/`);
    await worker.evaluate(() => self.testmate.useLoopback());
  });

  test.afterEach(() => context.close());

  test('loads with the stable ID and connects with hello, then welcome', async () => {
    expect(new URL(worker.url()).host).toBe(EXTENSION_ID);
    const hello = await host.waitFor((m) => m.type === 'hello');
    expect(hello.mac).toBeUndefined();
    expect(hello.body).toMatchObject({ protocol: 1, extensionId: EXTENSION_ID, extensionVersion: EXT_VERSION });

    await host.deliver(host.envelope('welcome', { secret: host.secret }, null));
    const status = await host.waitFor((m) => m.type === 'status');
    expect(status.mac).toBe(host.mac(status));
    expect(status.body).toMatchObject({ state: 'idle', runId: null });

    await host.deliver(host.envelope('ping', { nonce: 'n-1' }));
    const pong = await host.waitFor((m) => m.type === 'pong');
    expect(pong.body).toEqual({ nonce: 'n-1' });
    expect(pong.mac).toBe(host.mac(pong));

    const popup = await context.newPage();
    await popup.goto(`chrome-extension://${EXTENSION_ID}/popup.html`);
    await expect(popup.locator('#connection')).toHaveText('Connected to Testmate QA Evidence');
    await expect(popup.locator('#idle')).toBeVisible();
  });

  test('records, masks and batches calls and console errors from the tab and its popup', async () => {
    await host.deliver(host.envelope('welcome', { secret: host.secret }, null));
    const tabId = await tabIdOf(worker, `${base}/`);
    await host.deliver(host.envelope('runStarted', { runId: 'run-1', tabId }));
    const started = await host.waitFor((m, p) => m.type === 'status' && p.state === 'recording');
    expect(started.body).toMatchObject({ runId: 'run-1', tabs: [{ id: tabId, title: 'Extension fixture' }] });

    await page.click('#ok');
    await expect(page.locator('#done')).toHaveText('ok');
    await page.click('#fail');
    await expect(page.locator('#done')).toHaveText('fail');
    await page.click('#log');
    await page.click('#burst');
    await expect(page.locator('#done')).toHaveText('burst');

    const [opened] = await Promise.all([context.waitForEvent('page'), page.click('#popup')]);
    await host.waitFor((m, p) => m.type === 'status' && p.tabs.length === 2);
    await opened.waitForLoadState();
    await opened.click('#ok');
    await expect(opened.locator('#done')).toHaveText('ok');
    const popupTabId = await tabIdOf(worker, `${base}/?from=popup`);
    await host.waitFor((m, p) => m.type === 'calls' && p.calls.some((c) => c.tabId === popupTabId));

    await host.deliver(host.envelope('runEnded', { runId: 'run-1' }));
    const ended = await host.waitFor((m, p) => m.type === 'status' && p.reason === 'runEnded');
    expect(ended.body.state).toBe('idle');
    expect(await extensionHoldsTab(worker, tabId)).toBe(false);
    expect(await extensionHoldsTab(worker, popupTabId)).toBe(false);

    // Envelope rules: v1, every message after hello signed, sequence numbers rising, 1 MB cap.
    const messages = await host.collect();
    messages.forEach((m, i) => {
      expect(m.v).toBe(1);
      expect(m.seq).toBe(i + 1);
      expect(Buffer.byteLength(JSON.stringify(m))).toBeLessThanOrEqual(MAX_MESSAGE_BYTES);
      if (m.type !== 'hello') expect(m.mac).toBe(host.mac(m));
    });
    expect(JSON.stringify(messages)).not.toContain('fixture-');

    const batches = host.of('calls');
    for (const batch of batches) {
      expect(batch.runId).toBe('run-1');
      expect(batch.calls.length).toBeLessThanOrEqual(50);
    }
    const apiCalls = batches.flatMap((b) => b.calls).filter((c) => new URL(c.url).pathname.startsWith('/api/'));
    expect(apiCalls).toHaveLength(63);
    expect(batches.length).toBeGreaterThanOrEqual(2);

    const ok = apiCalls.find((c) => c.url === `${base}/api/ok?n=0` && c.tabId === tabId);
    expect(ok).toMatchObject({ method: 'POST', status: 200, resourceType: 'Fetch', error: null });
    expect(ok.request.headers.Authorization).toBe(MASK);
    expect(JSON.parse(ok.request.body)).toEqual({ user: { name: 'Ann', password: MASK }, token: MASK });
    expect(JSON.parse(ok.response.body)).toEqual({ ok: true, session: { accessToken: MASK } });
    expect(ok._masked).toEqual(
      expect.arrayContaining([
        'request.headers:Authorization',
        'request.body:$.user.password',
        'request.body:$.token',
        'response.body:$.session.accessToken',
      ]),
    );

    const fail = apiCalls.find((c) => c.status === 500);
    expect(fail.url).toBe(`${base}/api/fail?access_token=${MASK}`);
    expect(JSON.parse(fail.response.body)).toEqual({ error: 'boom' });
    expect(fail._masked).toContain('url:access_token');

    const consoleEntries = host.of('console').flatMap((b) => b.entries);
    expect(consoleEntries).toContainEqual(
      expect.objectContaining({ level: 'error', source: 'console', text: `checkout failed password=${MASK}` }),
    );
    expect(ended.body.calls).toBe(batches.flatMap((b) => b.calls).length);
  });

  test('drops run messages without a valid HMAC (EC-S7.24)', async () => {
    await host.deliver(host.envelope('welcome', { secret: host.secret }, null));
    await host.waitFor((m) => m.type === 'status');
    const tabId = await tabIdOf(worker, `${base}/`);

    await host.deliver(host.envelope('runStarted', { runId: 'forged' }, crypto.randomBytes(32).toString('base64')));
    await host.deliver(host.envelope('runStarted', { runId: 'unsigned' }, null));
    const ping = host.envelope('ping', { nonce: 'n-2' });
    await host.deliver(ping);
    const replay = host.envelope('runStarted', { runId: 'replayed', tabId });
    replay.seq = ping.seq;
    replay.mac = host.mac(replay);
    await host.deliver(replay);

    expect((await host.collect()).map((m) => m.type)).toEqual(['hello', 'status', 'pong']);
    expect(await extensionHoldsTab(worker, tabId)).toBe(false);
  });

  test('the popup shows the tab under test and the count, and Stop recording detaches', async () => {
    // Opened before the run starts: Playwright gives new pages the active tab as their opener,
    // and the extension records every tab opened from the tab under test.
    const popup = await context.newPage();
    await popup.goto(`chrome-extension://${EXTENSION_ID}/popup.html`);
    await host.deliver(host.envelope('welcome', { secret: host.secret }, null));
    const tabId = await tabIdOf(worker, `${base}/`);
    await host.deliver(host.envelope('runStarted', { runId: 'run-2', tabId }));
    await host.waitFor((m, p) => m.type === 'status' && p.state === 'recording');
    await expect(popup.locator('#connection')).toHaveText('Connected to Testmate QA Evidence');
    await expect(popup.locator('#tab-title')).toHaveText('Extension fixture');

    await page.click('#ok');
    await expect(popup.locator('#calls')).toHaveText('1');

    await popup.getByRole('button', { name: 'Stop recording' }).click();
    const stopped = await host.waitFor((m, p) => m.type === 'status' && p.reason === 'stoppedByUser');
    expect(stopped.body).toMatchObject({ state: 'idle', runId: 'run-2', calls: 1, stopped: true });
    // F11-2: the popup says recording stopped (the run is still open), not "Not recording".
    await expect(popup.locator('#stopped')).toContainText('Recording stopped on "Extension fixture"');
    await expect(popup.locator('#idle')).toBeHidden();
    expect(await extensionHoldsTab(worker, tabId)).toBe(false);
  });
});

test('without the native host the popup says so and links to the install guide (EC-S7.01)', async () => {
  const { context } = await launch();
  try {
    const popup = await context.newPage();
    await popup.goto(`chrome-extension://${EXTENSION_ID}/popup.html`);
    await expect(popup.locator('#connection')).toHaveText('Testmate QA Evidence is not installed for this browser');
    const guide = popup.getByRole('link', { name: 'Open the install guide' });
    await expect(guide).toHaveAttribute('href', 'INSTALL.md');
    const [opened] = await Promise.all([context.waitForEvent('page'), guide.click()]);
    await expect(opened.locator('body')).toContainText('Load unpacked');
  } finally {
    await context.close();
  }
});
