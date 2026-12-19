// Seeded personal-data corpus (AC-S07.N2, EC-S7.22): every value is masked in every place it
// can appear, and a false-positive set (timestamps, ids, prices, UUIDs, dates, versions, IPs) stays.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import {
  MASK,
  maskBody,
  maskCall,
  maskFormEncoded,
  maskHeaders,
  maskJson,
  maskText,
  maskUrl,
  sensitiveCategory,
} from '../mask.js';
import { toWireConsoleEntry } from '../calls.js';

const corpus = JSON.parse(readFileSync(new URL('./pii-corpus.json', import.meta.url), 'utf8'));

// Every piece of the value that would identify it: the value, its digits, its tokens, encoded forms.
function fragments(value) {
  const parts = new Set([value, encodeURIComponent(value), encodeURIComponent(value).replace(/%20/g, '+')]);
  const digits = value.replace(/\D/g, '');
  if (digits.length >= 6) parts.add(digits);
  for (const token of value.split(/[\s,]+/)) {
    if (token.replace(/[^A-Za-z0-9]/g, '').length >= 3) {
      parts.add(token);
      parts.add(encodeURIComponent(token));
    }
  }
  return [...parts];
}

function assertNoLeak(output, value, where) {
  const text = typeof output === 'string' ? output : JSON.stringify(output);
  for (const part of fragments(value)) assert.ok(!text.includes(part), `${where}: "${part}" of "${value}" left in ${text}`);
}

function call({ url = 'https://shop.test/api', headers = {}, body = null, contentType = 'application/json' }) {
  return {
    url,
    redirects: [],
    request: { headers: { 'Content-Type': contentType, ...headers }, body },
    response: { headers: {}, mimeType: 'application/json', body: null },
  };
}

// Each entry in every place it can appear, with its name as a hint.
function namedPlaces({ name, value }) {
  const enc = encodeURIComponent(value);
  return {
    header: maskHeaders({ [`X-${name}`]: value }),
    query: maskUrl(`https://shop.test/api?step=2&${name}=${enc}`),
    'json at depth': maskBody(
      JSON.stringify({ data: { customer: { profiles: [{ id: 7, [name]: value }] } } }),
      'application/json',
    ),
    'graphql variables': maskBody(JSON.stringify({ query: 'mutation Pay', variables: { input: { [name]: value } } }), ''),
    'form body': maskBody(`step=2&${name}=${enc}`, 'application/x-www-form-urlencoded'),
    'plain text': maskText(`checkout failed ${name}: ${value}`),
    'text name=value': maskText(`${name}=${value}`),
    'quoted text': maskText(`payload {"${name}": "${value}", "step": 2}`),
    'broken json body': maskBody(`{"${name}": "${value}", "step": `, 'application/json'),
  };
}

// The value with no name to go on: only value detectors can catch it.
function unnamedPlaces({ value }) {
  return {
    'header value': maskHeaders({ 'X-Note': `contact ${value} please` }),
    'query value': maskUrl(`https://shop.test/api?q=${encodeURIComponent(`ref ${value}`)}`),
    'url path': maskUrl(`https://shop.test/users/${encodeURIComponent(value)}/orders`),
    'json string': maskBody(JSON.stringify({ meta: { note: `paid by ${value} today` } }), 'application/json'),
    'form value': maskBody(`note=${encodeURIComponent(`call ${value}`)}`, 'application/x-www-form-urlencoded'),
    'console text': maskText(`Error: lookup for ${value} failed`),
    'html body': maskBody(`<p>Contact: <b>${value}</b></p>`, 'text/html'),
  };
}

test('corpus names map to the expected reason', () => {
  for (const entry of corpus.personal) assert.equal(sensitiveCategory(entry.name), entry.category, entry.name);
});

test('AC-S07.N2: every personal value with its name is masked everywhere (0 unmasked)', () => {
  let checked = 0;
  for (const entry of corpus.personal) {
    for (const [where, result] of Object.entries(namedPlaces(entry))) {
      assertNoLeak(result.value, entry.value, `${entry.name} / ${where}`);
      assert.ok(result.reasons.length > 0, `${entry.name} / ${where}: no reason given`);
      checked += 1;
    }
  }
  assert.ok(checked >= corpus.personal.length * 9);
});

test('AC-S07.N2: values recognisable on their own are masked without a name (0 unmasked)', () => {
  const detectable = corpus.personal.filter((entry) => entry.detectable);
  assert.ok(detectable.length >= 15);
  for (const entry of detectable) {
    for (const [where, result] of Object.entries(unnamedPlaces(entry))) {
      assertNoLeak(result.value, entry.value, `${entry.name} / ${where}`);
    }
  }
});

test('maskCall flags the reasons per call so the preview can say what was masked', () => {
  const masked = maskCall(
    call({
      url: 'https://shop.test/api/pay?email=jane.tester%40example.com',
      headers: { 'X-Phone': '+44 20 7946 0958' },
      body: JSON.stringify({ card: { number: '4111111111111111' }, payer: { vpa: 'demo-pay@ybl' }, note: 'IBAN GB82WEST12345698765432' }),
    }),
  );
  assert.deepEqual(masked._maskedReasons, ['card', 'email', 'iban', 'phone', 'upi']);
  assert.deepEqual(masked._masked, [
    'url:email',
    'request.headers:X-Phone',
    'request.body:$.card',
    'request.body:$.payer.vpa',
    'request.body:$.note',
  ]);
  const consoleEntry = toWireConsoleEntry({ text: 'sent OTP to +91 98765 43210', url: 'https://shop.test/app.js' });
  assert.equal(consoleEntry.text, `sent OTP to ${MASK}`);
  assert.deepEqual(consoleEntry._maskedReasons, ['phone']);
});

test('false positives: timestamps, ids, prices, UUIDs, dates, versions and IPs stay as they are', () => {
  for (const { name, value } of corpus.keep) {
    const enc = encodeURIComponent(value);
    const places = {
      header: maskHeaders({ [name]: value }),
      query: maskUrl(`https://shop.test/api?${name}=${enc}`),
      json: maskJson({ data: { items: [{ [name]: value }] } }),
      form: maskFormEncoded(`${name}=${enc}`),
      'text pair': maskText(`${name}: ${value}`),
      'free text': maskText(`seen ${value} at checkout`),
      'json text': maskText(`{"${name}": "${value}"}`),
    };
    for (const [where, result] of Object.entries(places)) {
      assert.deepEqual(result.masked, [], `${name}=${value} / ${where} was masked: ${JSON.stringify(result.value)}`);
    }
  }
});

test('false positives: numbers, booleans and nulls under personal-data names', () => {
  const { value, masked } = maskJson({
    emailVerified: true,
    phone: null,
    hasAddress: false,
    isMobile: 1,
    cardCount: 2,
    accountType: 'savings',
    ts: 1734567890123,
    id: 9007199254740991,
  });
  assert.deepEqual(masked, []);
  assert.equal(value.ts, 1734567890123);
});

test('names: technical addresses and settings are not personal data', () => {
  for (const name of ['ipAddress', 'IPAddress', 'remote_addr', 'macAddress', 'serverAddress', 'x-forwarded-for',
    'cardType', 'cardBrand', 'emailVerified', 'accountStatus', 'phoneCountry', 'wildcard', 'discard', 'iphone',
    'sec-ch-ua-mobile', 'span', 'company', 'pinned', 'hotel', 'zipper', 'content-type', 'user-agent']) {
    const reason = sensitiveCategory(name);
    // sec-ch-ua-mobile is a phone name, but its values ("?0") have too few digits to be masked.
    if (name === 'sec-ch-ua-mobile') assert.equal(maskHeaders({ [name]: '?0' }).masked.length, 0);
    else assert.equal(reason, null, name);
  }
  for (const name of ['billingAddress', 'home_address', 'emailAddress', 'e-mail', 'Mobile-No', 'telephone',
    'ccNumber', 'cc_number', 'expMonth', 'national_id', 'birthDate', 'ZIP', 'upi_id', 'X-User-Email']) {
    assert.notEqual(sensitiveCategory(name), null, name);
  }
});

test('value rules: Luhn, mod-97 and Verhoeff checks, UPI handles and file names', () => {
  const masks = (text) => maskText(text).reasons;
  assert.deepEqual(masks('4111 1111 1111 1112'), [], 'fails Luhn');
  assert.deepEqual(masks('GB82WEST12345698765433'), [], 'fails mod-97');
  // A 4-4-4 number failing Verhoeff is no Aadhaar, but it is still masked as a phone number.
  assert.deepEqual(masks('2345-6789-0124'), ['phone']);
  assert.deepEqual(masks('2345-6789-0125'), ['aadhaar']);
  assert.deepEqual(masks('lodash@latest user@localhost logo@2x.png'), []);
  assert.deepEqual(masks('pay jane@oksbi or x@paytm'), ['upi']);
  assert.deepEqual(masks('IBAN GB82 WEST 1234 5698 7654 32 OK'), ['iban']);
  assert.equal(maskText('IBAN GB82 WEST 1234 5698 7654 32 OK').value, `IBAN ${MASK} OK`);
  assert.deepEqual(masks('PAN ABCPE1234F, not ABCDE12345'), ['pan']);
});

test('credentials after an auth scheme in free text are masked, the scheme stays (QA round 2)', () => {
  for (const { text, scheme, secrets } of corpus.credentialsInText) {
    for (const variant of [text, `console: {"${text.replace(': ', '": "')}"}`, `fetch failed headers ${text}\nnext line`]) {
      const result = maskText(variant);
      for (const secret of secrets) assert.ok(!result.value.includes(secret), `"${secret}" left in ${result.value}`);
      assert.ok(result.value.includes(scheme), `scheme ${scheme} dropped: ${result.value}`);
      assert.ok(result.reasons.includes('secret'), variant);
    }
  }
  // Header objects are still masked whole by name.
  assert.deepEqual(maskHeaders({ 'Proxy-Authorization': 'Basic dXNlcjpwYXNz' }).value, { 'Proxy-Authorization': MASK });
  // Ordinary words after "Basic" or "Token" outside an Authorization header stay.
  assert.deepEqual(maskText('Basic plan selected; Token expired at 10:41').masked, []);
});

test('double-encoded emails are masked (QA round 2)', () => {
  for (const encoded of corpus.encodedEmails) {
    for (const result of [
      maskText(`redirect to /login?next=${encoded}`),
      maskUrl(`https://shop.test/u/${encoded}/orders`),
      maskUrl(`https://shop.test/r?to=${encoded}`),
    ]) {
      assert.ok(!result.value.includes('jane'), result.value);
      assert.ok(result.reasons.includes('email'), result.value);
    }
  }
});

test('URL userinfo is masked and the host stays readable (QA round 2)', () => {
  const a = maskUrl('https://user:pa55@a.test/path?x=1');
  assert.equal(a.value, `https://${MASK}@a.test/path?x=1`);
  assert.deepEqual(a.reasons, ['secret']);
  const b = maskUrl('https://jane.tester@example.com@shop.test/');
  assert.equal(b.value, `https://${MASK}@shop.test/`);
  const c = maskUrl('https://shop.test/a@b');
  assert.equal(c.value, 'https://shop.test/a@b');
});

test('amounts with decimals are not cards (QA round 2)', () => {
  for (const text of ['total 4111111111111111.50 EUR', 'x=5555555555554444.99', '0.4111111111111111', '14111111111111111']) {
    assert.deepEqual(maskText(text).masked, [], text);
  }
  assert.deepEqual(maskText('card 4111111111111111.').reasons, ['card'], 'a sentence-ending dot is not a decimal');
});

// ★ F11 review fixes (19 Dec): each case below leaked with the pre-F11 mask.js.
test('★ F11-3/4/5/23: tokens in URLs inside text, URL fragments, escaped JSON and session IDs are masked', () => {
  for (const { item, text, secrets, kept } of corpus.urlSecretsInText) {
    for (const [where, result] of [
      ['text', maskText(text)],
      ['header value', { value: maskHeaders({ 'X-Note': text }).value['X-Note'] }],
      ['console entry', { value: toWireConsoleEntry({ text, url: '' }).text }],
    ]) {
      for (const secret of secrets) assert.ok(!result.value.includes(secret), `${item} ${where}: "${secret}" left in ${result.value}`);
      if (where === 'text') for (const part of kept) assert.ok(result.value.includes(part), `${item}: "${part}" lost in ${result.value}`);
    }
  }
  const referer = maskHeaders({ Referer: 'https://demo.store.test/reset?token=synthTok9&step=2' });
  assert.equal(referer.value.Referer, `https://demo.store.test/reset?token=${MASK}&step=2`);
  assert.deepEqual(referer.masked, ['Referer']);
  assert.deepEqual(referer.reasons, ['secret']);
});

test('★ F11-4: URL fragments are masked field by field, OAuth codes on callbacks too', () => {
  for (const { url, secrets, kept } of corpus.urlFragments) {
    for (const result of [maskUrl(url), maskCall(call({ url })), toWireConsoleEntry({ text: 'x', url })]) {
      const text = JSON.stringify(result);
      for (const secret of secrets) assert.ok(!text.includes(secret), `"${secret}" left in ${text}`);
      assert.ok(text.includes(kept), `"${kept}" lost in ${text}`);
    }
  }
  assert.deepEqual(maskUrl('https://d.test/cb#id_token=a&x=1').masked, ['id_token']);
  // Plain anchors and routes without fields stay byte for byte.
  for (const url of ['https://d.test/p#section-2', 'https://d.test/app#/orders/42', 'https://d.test/a#b=c']) {
    assert.equal(maskUrl(url).value, url);
  }
});

test('★ F11-23: OAuth codes only next to state, on a callback path or in a token request; `code` elsewhere stays', () => {
  assert.equal(maskFormEncoded('grant_type=authorization_code&code=synthC1&redirect_uri=x').value,
    `grant_type=authorization_code&code=${MASK}&redirect_uri=x`);
  assert.equal(maskUrl('https://d.test/login?code=synthC2&state=s').value, `https://d.test/login?code=${MASK}&state=s`);
  for (const keep of ['https://d.test/countries?code=IN', 'https://d.test/api/errors?code=500&page=2']) {
    assert.deepEqual(maskUrl(keep).masked, [], keep);
  }
  assert.deepEqual(maskText('error code=500 state=failed').masked, []);
  assert.deepEqual(maskJson({ code: 'ERR_CARD', state: 'failed', session: { theme: 'dark' } }).masked, []);
});

// ★ F11 pass 2 (19 Dec): each case below leaked with the pre-F11 mask.js.
const leaksNone = (text, secrets, where) => {
  for (const secret of secrets) assert.ok(!text.includes(secret), `${where}: "${secret}" left in ${text}`);
};

test('★ P2-1: name/value lists in JSON are masked by the name field', () => {
  for (const { body, secrets, kept } of corpus.p2.nameValueLists) {
    const result = maskBody(JSON.stringify(body), 'application/json');
    leaksNone(result.value, secrets, 'body');
    for (const part of kept) assert.ok(result.value.includes(part), `"${part}" lost in ${result.value}`);
  }
});

test('★ P2-2: signed links, credential names and header names are masked', () => {
  for (const { url, secrets, kept } of corpus.p2.signedUrls) {
    for (const result of [maskUrl(url), maskText(`GET ${url} 403`), maskHeaders({ Referer: url })]) {
      const text = JSON.stringify(result.value);
      leaksNone(text, secrets, url);
      assert.ok(text.includes(kept), `"${kept}" lost in ${text}`);
    }
  }
  for (const name of corpus.p2.headerNames) assert.deepEqual(maskHeaders({ [name]: 'synthHeaderSecret' }).value, { [name]: MASK }, name);
  // `key` is a secret only in query strings, forms and headers, not as a JSON key.
  assert.deepEqual(maskJson({ key: 'i18n.title', items: [{ key: 'row-1' }] }).masked, []);
});

test('★ P2-3: personal data used as a JSON key or query name is masked and never copied into _masked', () => {
  for (const { body, secrets } of corpus.p2.keysAsData) {
    const call = maskCall({ url: 'https://shop.test/api', redirects: [], request: { headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) }, response: { headers: {}, mimeType: '', body: null } });
    leaksNone(JSON.stringify(call), secrets, 'call incl. _masked');
  }
  const twoKeys = maskJson({ 'a.one@example.com': 1, 'b.two@example.com': 2 });
  assert.deepEqual(Object.keys(twoKeys.value), [MASK, `${MASK}#2`]);
  const query = maskUrl('https://shop.test/p?demo%40example.com=1&x=2');
  leaksNone(JSON.stringify(query), ['demo'], 'query name');
  assert.ok(query.value.endsWith('&x=2'));
});

test('★ P2-4: base64-encoded JSON in bodies, params and text is decoded, masked whole when it holds data', () => {
  const b64 = Buffer.from(JSON.stringify({ event: 'Signup', properties: { distinct_id: 'jane.tester@example.com', phone: '+44 20 7946 0958' } })).toString('base64');
  const urlSafe = b64.replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
  for (const result of [
    maskBody(`data=${encodeURIComponent(b64)}&ip=1`, 'application/x-www-form-urlencoded'),
    maskUrl(`https://api.mixpanel.test/track?data=${urlSafe}`),
    maskBody(b64, 'text/plain'),
    maskText(`sending ${b64}`),
    maskBody(JSON.stringify({ batch: b64 }), 'application/json'),
  ]) {
    assert.ok(!JSON.stringify(result.value).includes(b64.slice(0, 40)), JSON.stringify(result.value));
    assert.ok(result.reasons.includes('email'), JSON.stringify(result));
  }
  // Base64 JSON with nothing to mask stays, so ids and harmless payloads are readable.
  const harmless = Buffer.from(JSON.stringify({ event: 'PageView', page: '/home' })).toString('base64');
  assert.equal(maskText(`sending ${harmless}`).value, `sending ${harmless}`);
});

test('★ P2-5: accented, non-Latin and IDN emails are masked whole', () => {
  for (const email of ['josé.garcía@example.com', 'müller@example.de', 'राम@उदाहरण.भारत', 'தமிழ்@எடுத்துக்காட்டு.இந்தியா']) {
    assert.equal(maskText(`contact ${email} today`).value, `contact ${MASK} today`, email);
  }
});

test('★ P2-6: the OAuth code in a JSON token request is masked', () => {
  const result = maskBody(JSON.stringify(corpus.p2.tokenRequestJson), 'application/json');
  leaksNone(result.value, ['synthAuthCodeJson'], 'token request');
  assert.ok(result.value.includes('authorization_code'));
  assert.deepEqual(maskJson({ code: 'ERR_CARD', message: 'declined' }).masked, []);
});

test('★ P2-8: masking keeps every digit of numbers it does not mask', () => {
  const result = maskBody(corpus.p2.bigNumbers, 'application/json');
  assert.equal(result.value, `{"orderId":12345678901234567891,"price":1.50,"ratio":1e3,"password":"${MASK}","n":3}`);
  // A card number written as a JSON number is still masked.
  assert.equal(maskBody('{"pan":4111111111111111,"id":12345678901234567891}', 'application/json').value, `{"pan":"${MASK}","id":12345678901234567891}`);
});

test('★ P2-9: passwords and tokens in XML and HTML form fields are masked', () => {
  for (const { text, secrets, kept } of corpus.p2.markup) {
    for (const result of [maskText(text), maskBody(text, 'text/html'), maskBody(text, 'application/soap+xml')]) {
      leaksNone(result.value, secrets, 'markup');
      for (const part of kept) assert.ok(result.value.includes(part), `"${part}" lost in ${result.value}`);
    }
  }
});

test('★ P2-11: unspaced Aadhaar only with a valid Verhoeff check, Indian mobiles only with a prefix; bare 10 digits stay', () => {
  assert.equal(maskText('aadhaar 234123412346 ok').value, `aadhaar ${MASK} ok`);
  assert.equal(maskText('order 234123412347 ok').value, 'order 234123412347 ok', 'Verhoeff fails: an id');
  for (const phone of ['+919876543210', '919876543210', '09876543210', '+91 9876543210', '0 9876543210']) {
    assert.equal(maskText(`call ${phone} now`).value, `call ${MASK} now`, phone);
    assert.ok(!maskUrl(`https://shop.test/users/${phone}`).value.includes('9876543210'), phone);
  }
  assert.equal(maskText('order 9876543210 shipped').value, 'order 9876543210 shipped');
  assert.equal(maskJson({ mobile: 9876543210 }).value.mobile, MASK, 'under a phone name');
});
