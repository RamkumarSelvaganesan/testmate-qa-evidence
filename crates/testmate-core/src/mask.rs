//! Masking of API calls and console text (PRD Appendix F: Masking).
//!
//! Field names are matched as whole tokens: `paymentToken` and `x-auth-token`
//! match `token`, `tokenizer` does not. Value detectors also catch JWTs,
//! Bearer values and Luhn-valid card numbers. Correlation IDs are never masked.

use serde_json::Value;

pub const DEFAULT_MASK: [&str; 18] = [
    "authorization",
    "cookie",
    "set-cookie",
    "token",
    "secret",
    "password",
    "otp",
    "card",
    "cvv",
    "cvc",
    "pan",
    "expiry",
    "upi",
    "iban",
    "account",
    "email",
    "phone",
    "address",
];

pub const DEFAULT_CORRELATION: [&str; 5] = [
    "traceparent",
    "x-request-id",
    "x-correlation-id",
    "x-amzn-trace-id",
    "cf-ray",
];

pub const MASKED: &str = "••••• masked";

#[derive(Debug, Clone)]
pub struct Masker {
    names: Vec<String>,
    keep: Vec<String>,
}

impl Default for Masker {
    fn default() -> Self {
        Self::new(DEFAULT_MASK.iter().copied(), DEFAULT_CORRELATION.iter().copied())
    }
}

/// Split `paymentToken`, `x-auth-token`, `card_number` into lower-case words.
fn words(name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut prev_lower = false;
    for c in name.chars() {
        if !c.is_alphanumeric() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            prev_lower = false;
            continue;
        }
        if c.is_uppercase() && prev_lower && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        prev_lower = c.is_lowercase() || c.is_ascii_digit();
        cur.extend(c.to_lowercase());
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

impl Masker {
    pub fn new<'a>(names: impl IntoIterator<Item = &'a str>, keep: impl IntoIterator<Item = &'a str>) -> Self {
        Masker {
            names: names.into_iter().map(str::to_ascii_lowercase).collect(),
            keep: keep.into_iter().map(str::to_ascii_lowercase).collect(),
        }
    }

    /// True when a header or field name must be masked.
    pub fn is_sensitive_name(&self, name: &str) -> bool {
        let lower = name.to_ascii_lowercase();
        if self.keep.contains(&lower) {
            return false;
        }
        if self.names.contains(&lower) {
            return true;
        }
        let ws = words(name);
        self.names.iter().any(|n| {
            let nw = words(n);
            !nw.is_empty() && ws.windows(nw.len()).any(|w| w == nw.as_slice())
        })
    }

    /// Mask a JSON value in place; returns how many fields were masked.
    pub fn mask_json(&self, v: &mut Value) -> usize {
        match v {
            Value::Object(map) => {
                let mut n = 0;
                for (k, val) in map.iter_mut() {
                    if self.is_sensitive_name(k) && !val.is_object() && !val.is_array() {
                        if !val.is_null() {
                            *val = Value::String(MASKED.into());
                            n += 1;
                        }
                    } else {
                        n += self.mask_json(val);
                    }
                }
                n
            }
            Value::Array(items) => items.iter_mut().map(|i| self.mask_json(i)).sum(),
            Value::String(s) if looks_secret(s) => {
                *s = MASKED.into();
                1
            }
            _ => 0,
        }
    }

    /// Mask the query string of a URL.
    pub fn mask_url(&self, url: &str) -> (String, usize) {
        let Some((base, query)) = url.split_once('?') else {
            return (url.to_string(), 0);
        };
        let (query, frag) = match query.split_once('#') {
            Some((q, f)) => (q, Some(f)),
            None => (query, None),
        };
        let mut n = 0;
        let parts: Vec<String> = query
            .split('&')
            .map(|kv| match kv.split_once('=') {
                Some((k, v)) if self.is_sensitive_name(k) || looks_secret(v) => {
                    n += 1;
                    format!("{k}=masked")
                }
                _ => kv.to_string(),
            })
            .collect();
        let mut out = format!("{base}?{}", parts.join("&"));
        if let Some(f) = frag {
            out.push('#');
            out.push_str(f);
        }
        (out, n)
    }
}

/// JWT, Bearer value, or a Luhn-valid card number.
pub fn looks_secret(s: &str) -> bool {
    let t = s.trim();
    if t.len() > 7 && t[..7].eq_ignore_ascii_case("bearer ") {
        return true;
    }
    let parts: Vec<&str> = t.split('.').collect();
    if parts.len() == 3
        && parts[0].starts_with("eyJ")
        && parts
            .iter()
            .all(|p| p.len() >= 4 && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
    {
        return true;
    }
    luhn_card(t)
}

fn luhn_card(s: &str) -> bool {
    if !s.chars().all(|c| c.is_ascii_digit() || c == ' ' || c == '-') {
        return false;
    }
    let digits: Vec<u32> = s.chars().filter_map(|c| c.to_digit(10)).collect();
    if !(13..=19).contains(&digits.len()) {
        return false;
    }
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(i, d)| {
            if i % 2 == 1 {
                let x = d * 2;
                if x > 9 {
                    x - 9
                } else {
                    x
                }
            } else {
                *d
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn whole_token_names() {
        let m = Masker::default();
        for n in [
            "Authorization",
            "paymentToken",
            "x-auth-token",
            "card_number",
            "PHONE",
            "billingAddress",
            "user.email",
        ] {
            assert!(m.is_sensitive_name(n), "{n}");
        }
        for n in [
            "tokenizer",
            "orderId",
            "pincode",
            "x-request-id",
            "traceparent",
            "panel",
        ] {
            assert!(!m.is_sensitive_name(n), "{n}");
        }
    }

    #[test]
    fn json_at_any_depth_and_values() {
        let m = Masker::default();
        let mut v = json!({
            "orderId": "OD-55120",
            "address": {"phone": "98765 43210", "pincode": "560001"},
            "paymentToken": "tok_123",
            "items": [{"note": "Bearer abc.def"}, {"cardNumber": null}],
            "graphql": {"variables": {"otp": "1234"}},
            "raw": "4111 1111 1111 1111"
        });
        let n = m.mask_json(&mut v);
        assert_eq!(v["orderId"], "OD-55120");
        assert_eq!(v["address"]["phone"], MASKED);
        assert_eq!(v["address"]["pincode"], "560001");
        assert_eq!(v["paymentToken"], MASKED);
        assert_eq!(v["items"][0]["note"], MASKED);
        assert_eq!(v["graphql"]["variables"]["otp"], MASKED);
        assert_eq!(v["raw"], MASKED);
        assert_eq!(n, 5);
    }

    #[test]
    fn url_query() {
        let (u, n) =
            Masker::default().mask_url("https://demo-store.example/api?pincode=560001&token=abc&email=a%40b.c#top");
        assert_eq!(
            u,
            "https://demo-store.example/api?pincode=560001&token=masked&email=masked#top"
        );
        assert_eq!(n, 2);
    }

    #[test]
    fn detectors() {
        assert!(looks_secret("eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2lnbmF0dXJl"));
        assert!(!looks_secret("4111 1111 1111 1112"));
        assert!(!looks_secret("560001"));
    }
}
