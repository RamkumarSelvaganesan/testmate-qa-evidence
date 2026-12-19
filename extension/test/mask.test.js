import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  MASK,
  isSensitiveName,
  looksSecret,
  maskBody,
  maskCall,
  maskFormEncoded,
  maskHeaders,
  maskJson,
  maskText,
  maskUrl,
} from '../mask.js';

test('sensitive names follow the spec list (I3)', () => {
  for (const name of [
    'Authorization',
    'Cookie',
    'Set-Cookie',
    'x-api-key',
    'access_token',
    'refreshToken',
    'X-CSRF-Token',
    'client_secret',
    'newPassword',
    'otp',
    'otpCode',
    'card',
    'cardNumber',
    'creditcard',
    'cvv',
    'card_cvc',
  ]) {
    assert.equal(isSensitiveName(name), true, name);
  }
  for (const name of ['footprint', 'content-type', 'id', 'name', 'status', 'x-request-id', 'accept']) {
    assert.equal(isSensitiveName(name), false, name);
  }
});

test('value detectors catch JWTs, Bearer values and Luhn-valid card numbers only', () => {
  assert.equal(looksSecret('eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2lnbmF0dXJl'), true);
  assert.equal(looksSecret('Bearer abc.def'), true);
  assert.equal(looksSecret('4111 1111 1111 1111'), true);
  assert.equal(looksSecret('4111111111111112'), false, 'fails Luhn');
  assert.equal(looksSecret(1734567890123), false, 'a 13-digit epoch timestamp is not a card');
  assert.equal(looksSecret('hello'), false);
});

test('headers: sensitive names are masked and flagged, others kept', () => {
  const { value, masked } = maskHeaders({
    Authorization: 'Bearer abc',
    'Content-Type': 'application/json',
    'X-Debug': 'Bearer leaked',
  });
  assert.deepEqual(value, { Authorization: MASK, 'Content-Type': 'application/json', 'X-Debug': `Bearer ${MASK}` });
  assert.deepEqual(masked, ['Authorization', 'X-Debug']);
});

test('free text: a Bearer value after a sensitive name is masked whole', () => {
  const { value } = maskText("headers: { Authorization: 'Bearer abc-123' }");
  assert.ok(!value.includes('abc-123'), value);
});

test('URL query: only sensitive values change, the rest stays byte for byte', () => {
  const { value, masked } = maskUrl('https://a.test/p?id=7&access_token=abc%20d&q=x+y#frag?id=keep');
  assert.equal(value, `https://a.test/p?id=7&access_token=${MASK}&q=x+y#frag?id=keep`);
  assert.deepEqual(masked, ['access_token']);
  assert.deepEqual(maskUrl('https://a.test/p'), { value: 'https://a.test/p', masked: [], reasons: [] });
});

test('form-urlencoded bodies', () => {
  assert.deepEqual(maskFormEncoded('user=ann&password=p%40ss&flag'), {
    value: `user=ann&password=${MASK}&flag`,
    masked: ['password'],
    reasons: ['password'],
  });
});

test('JSON is masked at any depth, including whole objects under a sensitive key', () => {
  const { value, masked } = maskJson({
    user: { name: 'Ann', password: 'hunter2', profile: { tokens: [{ refreshToken: 'r1' }] } },
    card: { number: '4111111111111111', expiry: '12/30' },
    items: [{ cvv: 123 }, { note: 'eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2ln' }],
    otp: null,
  });
  assert.deepEqual(value, {
    user: { name: 'Ann', password: MASK, profile: { tokens: MASK } },
    card: MASK,
    items: [{ cvv: MASK }, { note: MASK }],
    otp: null,
  });
  assert.deepEqual(masked, ['$.user.password', '$.user.profile.tokens', '$.card', '$.items[0].cvv', '$.items[1].note']);
});

test('maskBody keeps the original text when nothing is masked', () => {
  const body = '{ "id": 1,\n  "ok": true }';
  assert.deepEqual(maskBody(body, 'application/json'), { value: body, masked: [], reasons: [] });
  assert.deepEqual(maskBody('{"token":"t"}', 'text/plain'), { value: `{"token":"${MASK}"}`, masked: ['$.token'], reasons: ['secret'] });
  assert.deepEqual(maskBody('not json {', 'application/json').masked, []);
  assert.deepEqual(maskBody(null, 'application/json'), { value: null, masked: [], reasons: [] });
});

test('multipart bodies keep only part names, file names and sizes', () => {
  const body = [
    '--XyZ',
    'Content-Disposition: form-data; name="password"',
    '',
    'hunter2',
    '--XyZ',
    'Content-Disposition: form-data; name="avatar"; filename="me.png"',
    'Content-Type: image/png',
    '',
    'PNGDATA',
    '--XyZ--',
    '',
  ].join('\r\n');
  const { value } = maskBody(body, 'multipart/form-data; boundary=XyZ');
  assert.equal(value, 'password: 7 bytes\navatar (me.png): 7 bytes');
  assert.ok(!value.includes('hunter2'));
});

test('free text: key-value pairs, Bearer values, JWTs and card numbers', () => {
  const { value, masked } = maskText(
    'login failed password=hunter2 for {"token": "abc"} Bearer xyz.1 card 4111-1111-1111-1111 at 1734567890123',
  );
  assert.equal(
    value,
    `login failed password=${MASK} for {"token": "${MASK}"} Bearer ${MASK} card ${MASK} at 1734567890123`,
  );
  assert.deepEqual(masked, ['bearer', 'card-number', 'password', 'token']);
});

test('maskCall masks every part and flags each place (EC-S7.22 seeded corpus)', () => {
  const secrets = ['hunter2', 'sk_live_123', 'sess-9', 'abc.def', '4111111111111111', '999', 'r-tok'];
  const call = maskCall({
    url: 'https://shop.test/api/pay?api_key=sk_live_123&step=2',
    redirects: [{ url: 'https://shop.test/old?token=r-tok', status: 302 }],
    request: {
      headers: { Cookie: 'sid=sess-9', Authorization: 'Bearer abc.def', 'Content-Type': 'application/json' },
      body: JSON.stringify({ card: { pan: '4111111111111111', cvc: '999' }, password: 'hunter2', amount: 5 }),
    },
    response: {
      headers: { 'Set-Cookie': 'sid=sess-9; HttpOnly' },
      mimeType: 'application/json',
      body: JSON.stringify({ ok: false, error: 'card declined', session: { accessToken: 'r-tok' } }),
    },
  });
  const wire = JSON.stringify(call);
  for (const secret of secrets) assert.ok(!wire.includes(secret), `unmasked: ${secret}`);
  assert.ok(wire.includes('card declined'), 'ordinary values are kept');
  assert.deepEqual(call._masked, [
    'url:api_key',
    'redirect:token',
    'request.headers:Cookie',
    'request.headers:Authorization',
    'request.body:$.card',
    'request.body:$.password',
    'response.headers:Set-Cookie',
    'response.body:$.session.accessToken',
  ]);
});
