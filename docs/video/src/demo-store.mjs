// Fictional "Demo Store" pages: the app under test in the walkthrough video.
// Demo data only; no real shop, brand or person.
const css = `
*{box-sizing:border-box}body{margin:0;font:15px/1.45 system-ui,-apple-system,"Segoe UI",sans-serif;background:#f6f7fb;color:#1c1f26}
header{background:#1f3a8a;color:#fff;padding:14px 32px;display:flex;gap:28px;align-items:center}
header b{font-size:20px;letter-spacing:.3px}header .cart{margin-left:auto;background:#ffffff22;padding:4px 12px;border-radius:14px}
.search{flex:0 1 360px;background:#fff;color:#333;border-radius:6px;padding:6px 12px}
main{padding:26px 32px}h2{margin:0 0 16px}
.grid{display:grid;grid-template-columns:repeat(4,1fr);gap:18px}
.card{background:#fff;border-radius:10px;padding:16px;box-shadow:0 1px 4px #0002}
.img{height:120px;border-radius:8px;background:linear-gradient(135deg,#c7d2fe,#e0e7ff);display:grid;place-items:center;font-size:44px;color:#1f3a8a}
.price{font-weight:700;margin-top:6px}.stars{color:#b7791f}
.btn{display:inline-block;padding:10px 18px;border-radius:8px;background:#1f3a8a;color:#fff;font-weight:600}
.two{display:grid;grid-template-columns:2fr 1fr;gap:22px}
.ok{background:#e7f5ec;color:#1d5c36;padding:10px 14px;border-radius:8px;margin-bottom:14px}
.err{background:#fde8e6;color:#8f1d14;padding:14px 16px;border-radius:8px;margin:14px 0;border:1px solid #f3b4ae}
label{display:block;margin:10px 0 4px;color:#555;font-size:13px}.in{background:#fff;border:1px solid #ccd;border-radius:6px;padding:8px 10px}
`;
const head = (cart) => `<header><b>Demo Store</b><span class="search">wireless headphones</span><span>Deals</span><span>Help</span><span class="cart">Cart (${cart})</span></header>`;
const products = [
  ['🎧', 'Wireless headphones A1', '$59.00', '★★★★☆ 4.4'],
  ['🎧', 'Wireless headphones Lite', '$39.00', '★★★★☆ 4.1'],
  ['🎧', 'Over-ear headphones Pro', '$89.00', '★★★★★ 4.7'],
  ['🎧', 'Sport earbuds S', '$29.00', '★★★★☆ 4.0'],
];
const pages = {
  1: () => `${head(0)}<main><h2>12 results for “wireless headphones”</h2><div class="grid">${products
    .map(([i, n, p, s]) => `<div class="card"><div class="img">${i}</div><div style="margin-top:10px">${n}</div><div class="stars">${s}</div><div class="price">${p}</div></div>`)
    .join('')}</div></main>`,
  2: () => `${head(1)}<main><div class="ok">✓ Added to cart: Wireless headphones A1</div><div class="two"><div class="card"><div class="img" style="height:260px;font-size:90px">🎧</div></div>
    <div class="card"><h2>Wireless headphones A1</h2><div class="stars">★★★★☆ 4.4 · 212 reviews</div><p>Bluetooth 5.3, 30 h battery, USB-C charging.</p><div class="price" style="font-size:22px">$59.00</div><p><span class="btn">Add to cart</span></p></div></div></main>`,
  3: () => `${head(1)}<main><div class="two"><div class="card"><h2>Your cart</h2><p>Wireless headphones A1 × 1 — $59.00</p><p style="color:#555">Delivery: Standard (3–5 days)</p></div>
    <div class="card"><h3 style="margin-top:0">Order summary</h3><p>Subtotal $59.00</p><p>Shipping $0.00</p><hr><p><b>Total $59.00</b></p><span class="btn">Proceed to checkout</span></div></div></main>`,
  4: () => `${head(1)}<main><div class="two"><div class="card"><h2>Delivery address</h2><label>Full name</label><div class="in">Priya (test account)</div><label>Address</label><div class="in">1 Example Street, Demo City</div><label>Postcode</label><div class="in">600001</div><p style="margin-top:16px"><span class="btn">Continue to payment</span></p></div>
    <div class="card"><h3 style="margin-top:0">Order summary</h3><p>Wireless headphones A1 × 1</p><hr><p><b>Total $59.00</b></p></div></div></main>`,
  5: () => `${head(1)}<main><div class="two"><div class="card"><h2>Payment</h2><label>Card</label><div class="in">Test card •••• 1111</div><div class="err"><b>Something went wrong.</b><br>We couldn't take the payment. Please try again later. (Error 500)</div><span class="btn">Pay $59.00</span></div>
    <div class="card"><h3 style="margin-top:0">Order summary</h3><p>Wireless headphones A1 × 1</p><hr><p><b>Total $59.00</b></p></div></div></main>`,
  home: () => `${head(0)}<main><h2>Deals of the week</h2><div class="grid">${products
    .map(([i, n, p]) => `<div class="card"><div class="img">${i}</div><div style="margin-top:10px">${n}</div><div class="price">${p}</div></div>`)
    .join('')}</div></main>`,
};
export const demoStoreBody = (state) => pages[state]();
export const demoStoreCss = css;
export function demoStoreHtml(state) {
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Demo Store</title><style>${css}</style></head><body>${pages[state]()}</body></html>`;
}
