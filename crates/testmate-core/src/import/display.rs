//! Excel cell values as the text Excel shows (AC-M01.3, EC-2.10), en-US.
//!
//! Numbers follow the cell's number format code (`000` keeps `007`, `0%`
//! shows `15%`, `#,##0.00` shows `1,234.50`); dates and times
//! show what their date format shows (`m/d/yyyy` → `1/1/2025`). Pure code
//! with no calamine types, so it is tested without the `xlsx` feature.

/// Excel "General": whole numbers without decimals, others to 15 significant
/// digits with float noise trimmed (`0.1 + 0.2` shows `0.3`).
pub(crate) fn general(v: f64) -> String {
    if !v.is_finite() {
        return v.to_string();
    }
    if v.fract() == 0.0 && v.abs() < 1e15 {
        return format!("{v:.0}");
    }
    let int_digits = if v.abs() >= 1.0 {
        v.abs().log10().floor() as i32 + 1
    } else {
        0
    };
    let decimals = (15 - int_digits).clamp(0, 15) as usize;
    trim_zeros(format!("{v:.decimals$}"))
}

fn trim_zeros(s: String) -> String {
    if !s.contains('.') {
        return s;
    }
    let t = s.trim_end_matches('0').trim_end_matches('.');
    if t == "-0" {
        "0".into()
    } else {
        t.to_string()
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Lit(String),
    /// Digit placeholder: `0` (always), `#` (only if needed), `?` (space).
    Digit(char),
    Point,
}

/// Format a number with an Excel number format code (first matching section).
pub(crate) fn number(v: f64, code: &str) -> String {
    let code = code.trim();
    if code.is_empty() || code.eq_ignore_ascii_case("general") || code == "@" || !v.is_finite() {
        return general(v);
    }
    let sections = split_sections(code);
    let (section, signed) = match sections.len() {
        n if n >= 2 && v < 0.0 => (sections[1].as_str(), false),
        n if n >= 3 && v == 0.0 => (sections[2].as_str(), true),
        _ => (sections[0].as_str(), true),
    };
    if section.trim().eq_ignore_ascii_case("general") {
        return general(v);
    }
    let (toks, thousands, percents, exp) = tokenize(section);
    let has_digits = toks.iter().any(|t| matches!(t, Tok::Digit(_)));
    if !has_digits {
        // Only literals, e.g. `"Yes"`: Excel shows the literal text.
        return toks
            .iter()
            .map(|t| match t {
                Tok::Lit(s) => s.as_str(),
                _ => "",
            })
            .collect();
    }
    let mut x = v.abs() * 100f64.powi(percents as i32);
    let neg = v < 0.0 && signed;
    let point = toks.iter().position(|t| *t == Tok::Point);
    let frac_slots: Vec<char> = match point {
        Some(p) => toks[p + 1..]
            .iter()
            .filter_map(|t| match t {
                Tok::Digit(c) => Some(*c),
                _ => None,
            })
            .collect(),
        None => Vec::new(),
    };
    let mut exponent = None;
    if exp.is_some() && x != 0.0 {
        let int_slots = toks[..point.unwrap_or(toks.len())]
            .iter()
            .filter(|t| matches!(t, Tok::Digit(_)))
            .count()
            .max(1) as i32;
        let e = x.log10().floor() as i32 - (int_slots - 1);
        x /= 10f64.powi(e);
        exponent = Some(e);
    } else if exp.is_some() {
        exponent = Some(0);
    }
    let fixed = format!("{x:.prec$}", prec = frac_slots.len());
    let (int_str, frac_str) = fixed.split_once('.').unwrap_or((fixed.as_str(), ""));
    let int_digits: Vec<char> = if int_str == "0" {
        Vec::new()
    } else {
        int_str.chars().collect()
    };
    let int_toks = &toks[..point.unwrap_or(toks.len())];
    let mut out = if thousands {
        integer_grouped(int_toks, int_digits)
    } else {
        integer_filled(int_toks, int_digits)
    };

    if let Some(p) = point {
        let mut frac: Vec<char> = frac_str.chars().collect();
        // Trailing `#` drop zeros, trailing `?` turn zeros into spaces.
        for (i, slot) in frac_slots.iter().enumerate().rev() {
            if frac.get(i) != Some(&'0') {
                break;
            }
            match slot {
                '#' => {
                    frac.truncate(i);
                }
                '?' => frac[i] = ' ',
                _ => break,
            }
        }
        out.push('.');
        let mut fi = frac.into_iter();
        for t in &toks[p + 1..] {
            match t {
                Tok::Digit(_) => {
                    if let Some(d) = fi.next() {
                        out.push(d);
                    }
                }
                Tok::Lit(s) => out.push_str(s),
                Tok::Point => {}
            }
        }
    }
    if let (Some(e), Some(minus_only)) = (exponent, exp) {
        let sign = if e < 0 {
            "-"
        } else if minus_only {
            ""
        } else {
            "+"
        };
        out.push_str(&format!("E{sign}{:02}", e.abs()));
    }
    if neg && out.chars().any(|c| c.is_ascii_digit() && c != '0') {
        out.insert(0, '-');
    }
    out
}

/// Integer part without grouping: placeholders filled from the right, so
/// `000-00-0000` keeps its dashes; the leftmost placeholder takes any extra digits.
fn integer_filled(int_toks: &[Tok], mut digits: Vec<char>) -> String {
    let first_digit = int_toks.iter().position(|t| matches!(t, Tok::Digit(_)));
    let mut parts: Vec<String> = Vec::with_capacity(int_toks.len());
    for (i, t) in int_toks.iter().enumerate().rev() {
        match t {
            Tok::Lit(s) => parts.push(s.clone()),
            Tok::Digit(c) if Some(i) == first_digit => {
                if digits.is_empty() {
                    parts.push(pad(*c));
                } else {
                    parts.push(digits.iter().collect());
                    digits.clear();
                }
            }
            Tok::Digit(c) => parts.push(digits.pop().map(String::from).unwrap_or_else(|| pad(*c))),
            Tok::Point => {}
        }
    }
    parts.reverse();
    parts.concat()
}

/// Integer part with thousands separators (`#,##0`): literals before the
/// digits stay in front, the rest follow the number.
fn integer_grouped(int_toks: &[Tok], mut digits: Vec<char>) -> String {
    let min = int_toks.iter().filter(|t| **t == Tok::Digit('0')).count();
    while digits.len() < min {
        digits.insert(0, '0');
    }
    let first_digit = int_toks.iter().position(|t| matches!(t, Tok::Digit(_))).unwrap_or(0);
    let lit = |ts: &[Tok]| -> String {
        ts.iter()
            .filter_map(|t| match t {
                Tok::Lit(s) => Some(s.as_str()),
                _ => None,
            })
            .collect()
    };
    let grouped: String = group(&digits).into_iter().collect();
    format!(
        "{}{grouped}{}",
        lit(&int_toks[..first_digit]),
        lit(&int_toks[first_digit..])
    )
}

fn pad(c: char) -> String {
    match c {
        '0' => "0".into(),
        '?' => " ".into(),
        _ => String::new(),
    }
}

/// `1234567` → `1,234,567` (digits only, as chars).
fn group(d: &[char]) -> Vec<char> {
    let mut out = Vec::with_capacity(d.len() + d.len() / 3);
    for (i, c) in d.iter().enumerate() {
        if i > 0 && (d.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(*c);
    }
    out
}

/// Split a format code into its `;` sections, ignoring `;` inside quotes.
fn split_sections(code: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut quoted = false;
    let mut escaped = false;
    for c in code.chars() {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == '"' {
            quoted = !quoted;
        } else if c == ';' && !quoted {
            out.push(String::new());
            continue;
        }
        if let Some(last) = out.last_mut() {
            last.push(c);
        }
    }
    out
}

/// Tokens, thousands grouping, number of `%`, and the exponent kind
/// (`Some(true)` for `E-`, `Some(false)` for `E+`).
fn tokenize(section: &str) -> (Vec<Tok>, bool, usize, Option<bool>) {
    let mut toks = Vec::new();
    let mut thousands = false;
    let mut percents = 0;
    let mut exp = None;
    let mut lit = String::new();
    let mut chars = section.chars().peekable();
    let flush = |lit: &mut String, toks: &mut Vec<Tok>| {
        if !lit.is_empty() {
            toks.push(Tok::Lit(std::mem::take(lit)));
        }
    };
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                for q in chars.by_ref() {
                    if q == '"' {
                        break;
                    }
                    lit.push(q);
                }
            }
            '\\' => {
                if let Some(n) = chars.next() {
                    lit.push(n);
                }
            }
            '[' => {
                // Colour, condition or locale: not shown.
                for q in chars.by_ref() {
                    if q == ']' {
                        break;
                    }
                }
            }
            '_' | '*' => {
                // Padding and fill characters: no visible text in a cell value.
                chars.next();
            }
            '0' | '#' | '?' if exp.is_none() => {
                flush(&mut lit, &mut toks);
                toks.push(Tok::Digit(c));
            }
            '0' | '#' | '?' => {} // exponent digits: always at least two are shown
            '.' if !toks.contains(&Tok::Point) && exp.is_none() => {
                flush(&mut lit, &mut toks);
                toks.push(Tok::Point);
            }
            ',' => {
                let after_digit = matches!(toks.last(), Some(Tok::Digit(_))) && lit.is_empty();
                let before_digit = matches!(chars.peek(), Some('0' | '#' | '?'));
                if after_digit && before_digit {
                    thousands = true;
                } else if !after_digit {
                    lit.push(',');
                }
                // A trailing comma (scale by 1,000) is rare in test sheets: ignored.
            }
            '%' => {
                percents += 1;
                lit.push('%');
            }
            'E' | 'e' if matches!(chars.peek(), Some('+' | '-')) && exp.is_none() => {
                exp = Some(chars.next() == Some('-'));
            }
            other => lit.push(other),
        }
    }
    flush(&mut lit, &mut toks);
    (toks, thousands, percents, exp)
}

/// Parts of an Excel date and time, already rounded to the shown precision:
/// `(year, month, day, hour, minute, second, millisecond)`.
pub(crate) type DateParts = (u16, u8, u8, u8, u8, u8, u16);

#[derive(Debug, Clone, PartialEq)]
enum DTok {
    Lit(String),
    Year(usize),
    /// `m` run: month or minute, decided after tokenising.
    M(usize),
    Minute(usize),
    Day(usize),
    Hour(usize),
    Second(usize),
    /// Fraction of a second: number of digits.
    Frac(usize),
    AmPm(bool),
    /// `[h]`, `[m]`, `[s]`: elapsed time.
    Elapsed(char, usize),
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

/// An Excel date or time as Excel shows it with the cell's format code
/// (AC-M01.3, owner decision P2-10): `m/d/yyyy` gives `1/1/2025`,
/// `d-mmm-yy` gives `1-Jan-25`, `h:mm AM/PM` gives `2:30 PM`. A code with
/// no date or time part falls back to ISO (`2025-01-01 14:30`).
pub(crate) fn date_time(code: &str, serial: f64, p: DateParts) -> String {
    let sections = split_sections(code);
    let section = sections.first().map(String::as_str).unwrap_or("").trim();
    if section.is_empty() || section.eq_ignore_ascii_case("general") || section == "@" {
        return iso(serial, p);
    }
    let mut toks = date_tokens(section);
    // `m` is minutes right after an hour or right before seconds.
    let idx: Vec<usize> = (0..toks.len()).filter(|&i| !matches!(toks[i], DTok::Lit(_))).collect();
    for (k, &i) in idx.iter().enumerate() {
        if let DTok::M(n) = toks[i] {
            let after_hour = k > 0 && matches!(toks[idx[k - 1]], DTok::Hour(_) | DTok::Elapsed('h', _));
            let before_sec = idx
                .get(k + 1)
                .is_some_and(|&j| matches!(toks[j], DTok::Second(_) | DTok::Elapsed('s', _)));
            if n <= 2 && (after_hour || before_sec) {
                toks[i] = DTok::Minute(n);
            }
        }
    }
    if !toks.iter().any(|t| !matches!(t, DTok::Lit(_) | DTok::AmPm(_))) {
        return iso(serial, p);
    }
    let (y, mo, d, h, mi, s, ms) = p;
    let twelve = toks.iter().any(|t| matches!(t, DTok::AmPm(_)));
    let pm = h >= 12;
    let mut out = String::new();
    let two = |v: u32, n: usize| if n >= 2 { format!("{v:02}") } else { v.to_string() };
    for t in &toks {
        match t {
            DTok::Lit(s) => out.push_str(s),
            DTok::Year(n) if *n <= 2 => out.push_str(&format!("{:02}", y % 100)),
            DTok::Year(_) => out.push_str(&format!("{y:04}")),
            DTok::M(n) => match n {
                1 | 2 => out.push_str(&two(mo.into(), *n)),
                3 => out.push_str(&MONTHS[usize::from(mo.clamp(1, 12)) - 1][..3]),
                5 => out.push_str(&MONTHS[usize::from(mo.clamp(1, 12)) - 1][..1]),
                _ => out.push_str(MONTHS[usize::from(mo.clamp(1, 12)) - 1]),
            },
            DTok::Minute(n) => out.push_str(&two(mi.into(), *n)),
            DTok::Day(n) if *n <= 2 => out.push_str(&two(d.into(), *n)),
            DTok::Day(n) => {
                let wd = DAYS[((serial.floor() as i64) - 1).rem_euclid(7) as usize];
                out.push_str(if *n == 3 { &wd[..3] } else { wd });
            }
            DTok::Hour(n) => {
                let hh = if twelve {
                    match h % 12 {
                        0 => 12,
                        v => v,
                    }
                } else {
                    h
                };
                out.push_str(&two(hh.into(), *n));
            }
            DTok::Second(n) => out.push_str(&two(s.into(), *n)),
            DTok::Frac(n) => {
                let digits = format!("{ms:03}");
                out.push('.');
                out.push_str(&digits[..(*n).min(3)]);
            }
            DTok::AmPm(short) => out.push_str(match (short, pm) {
                (false, true) => "PM",
                (false, false) => "AM",
                (true, true) => "P",
                (true, false) => "A",
            }),
            DTok::Elapsed(unit, n) => {
                let secs = (serial.abs() * 86_400.0).round() as u64;
                let v = match unit {
                    'h' => secs / 3600,
                    'm' => secs / 60,
                    _ => secs,
                };
                out.push_str(&two(v as u32, *n));
            }
        }
    }
    out
}

fn date_tokens(section: &str) -> Vec<DTok> {
    let chars: Vec<char> = section.chars().collect();
    let mut toks: Vec<DTok> = Vec::new();
    let mut lit = String::new();
    let flush = |lit: &mut String, toks: &mut Vec<DTok>| {
        if !lit.is_empty() {
            toks.push(DTok::Lit(std::mem::take(lit)));
        }
    };
    let run = |i: usize, c: char| chars[i..].iter().take_while(|x| x.eq_ignore_ascii_case(&c)).count();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let lower = c.to_ascii_lowercase();
        let rest: String = chars[i..].iter().collect::<String>().to_ascii_lowercase();
        match lower {
            '"' => {
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    lit.push(chars[i]);
                    i += 1;
                }
                i += 1;
            }
            '\\' => {
                if let Some(n) = chars.get(i + 1) {
                    lit.push(*n);
                }
                i += 2;
            }
            '_' | '*' => i += 2,
            '[' => {
                let end = chars[i..]
                    .iter()
                    .position(|&x| x == ']')
                    .map(|p| i + p)
                    .unwrap_or(chars.len());
                let inner: String = chars[i + 1..end.min(chars.len())]
                    .iter()
                    .collect::<String>()
                    .to_ascii_lowercase();
                if !inner.is_empty() && inner.chars().all(|x| x == inner.as_bytes()[0] as char) {
                    if let Some(u @ ('h' | 'm' | 's')) = inner.chars().next() {
                        flush(&mut lit, &mut toks);
                        toks.push(DTok::Elapsed(u, inner.len()));
                    }
                }
                i = end + 1;
            }
            'y' => {
                let n = run(i, c);
                flush(&mut lit, &mut toks);
                toks.push(DTok::Year(n));
                i += n;
            }
            'm' => {
                let n = run(i, c);
                flush(&mut lit, &mut toks);
                toks.push(DTok::M(n));
                i += n;
            }
            'd' => {
                let n = run(i, c);
                flush(&mut lit, &mut toks);
                toks.push(DTok::Day(n));
                i += n;
            }
            'h' => {
                let n = run(i, c);
                flush(&mut lit, &mut toks);
                toks.push(DTok::Hour(n));
                i += n;
            }
            's' => {
                let n = run(i, c);
                flush(&mut lit, &mut toks);
                toks.push(DTok::Second(n));
                i += n;
            }
            '.' if chars.get(i + 1) == Some(&'0')
                && matches!(toks.last(), Some(DTok::Second(_) | DTok::Elapsed('s', _))) =>
            {
                let n = run(i + 1, '0');
                flush(&mut lit, &mut toks);
                toks.push(DTok::Frac(n));
                i += 1 + n;
            }
            'a' if rest.starts_with("am/pm") => {
                flush(&mut lit, &mut toks);
                toks.push(DTok::AmPm(false));
                i += 5;
            }
            'a' if rest.starts_with("a/p") => {
                flush(&mut lit, &mut toks);
                toks.push(DTok::AmPm(true));
                i += 3;
            }
            _ => {
                lit.push(c);
                i += 1;
            }
        }
    }
    flush(&mut lit, &mut toks);
    toks
}

/// ISO fallback: `2025-01-01`, `14:30`, `14:30:15`, `2025-01-01 14:30`.
fn iso(serial: f64, p: DateParts) -> String {
    let (y, mo, d, h, mi, s, _) = p;
    let time = if s > 0 {
        format!("{h:02}:{mi:02}:{s:02}")
    } else {
        format!("{h:02}:{mi:02}")
    };
    if serial.abs() < 1.0 {
        time
    } else if serial.fract() == 0.0 {
        format!("{y:04}-{mo:02}-{d:02}")
    } else {
        format!("{y:04}-{mo:02}-{d:02} {time}")
    }
}

/// Whether a format code shows fractions of a second (so the caller does not
/// round to the nearest second).
pub(crate) fn shows_fraction_of_second(code: &str) -> bool {
    date_tokens(split_sections(code).first().map(String::as_str).unwrap_or(""))
        .iter()
        .any(|t| matches!(t, DTok::Frac(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn general_numbers_as_excel_shows_them() {
        assert_eq!(general(7.0), "7");
        assert_eq!(general(19.99), "19.99");
        assert_eq!(general(0.1 + 0.2), "0.3");
        assert_eq!(general(-2.5), "-2.5");
        assert_eq!(general(1234567890123.0), "1234567890123");
    }

    #[test]
    fn leading_zero_formats_keep_zeros_ac_m01_3() {
        assert_eq!(number(7.0, "000"), "007");
        assert_eq!(number(42.0, "00000"), "00042");
        assert_eq!(number(123456.0, "000"), "123456");
        assert_eq!(number(123456789.0, "000-00-0000"), "123-45-6789");
        assert_eq!(number(14.0, "\"TC-\"000"), "TC-014");
        assert_eq!(number(0.0, "0"), "0");
        assert_eq!(number(0.0, "#"), "");
    }

    #[test]
    fn decimals_grouping_percent_and_currency() {
        assert_eq!(number(0.15, "0%"), "15%");
        assert_eq!(number(0.155, "0.00%"), "15.50%");
        assert_eq!(number(1234.5, "#,##0.00"), "1,234.50");
        assert_eq!(number(1234567.0, "#,##0"), "1,234,567");
        assert_eq!(number(999.0, "#,##0"), "999");
        assert_eq!(number(19.5, "$#,##0.00"), "$19.50");
        assert_eq!(number(-19.5, "$#,##0.00;($#,##0.00)"), "($19.50)");
        assert_eq!(number(-3.0, "0.0"), "-3.0");
        assert_eq!(number(2.5, "0.0#"), "2.5");
        assert_eq!(number(2.0, "[Red]0.00"), "2.00");
        assert_eq!(number(12345.0, "0.00E+00"), "1.23E+04");
        assert_eq!(number(5.0, "General"), "5");
        assert_eq!(number(5.0, "@"), "5");
    }

    /// P2-10 (owner): dates show as Excel shows them, like "007 stays 007".
    #[test]
    fn dates_and_times_as_excel_shows_them() {
        let jan1 = (2025, 1, 1, 0, 0, 0, 0);
        assert_eq!(date_time("m/d/yyyy", 45658.0, jan1), "1/1/2025");
        assert_eq!(date_time("mm/dd/yyyy", 45658.0, jan1), "01/01/2025");
        assert_eq!(date_time("dd/mm/yyyy", 45658.0, jan1), "01/01/2025");
        assert_eq!(date_time("d-mmm-yy", 45658.0, jan1), "1-Jan-25");
        assert_eq!(
            date_time("dddd, mmmm d, yyyy", 45658.0, jan1),
            "Wednesday, January 1, 2025"
        );
        assert_eq!(date_time("yyyy\\-mm\\-dd", 45658.0, jan1), "2025-01-01");
        assert_eq!(date_time("[$-409]mmm yyyy;@", 45658.0, jan1), "Jan 2025");
        let t = (1899, 12, 31, 14, 30, 5, 0);
        assert_eq!(date_time("h:mm AM/PM", 0.6, t), "2:30 PM");
        assert_eq!(date_time("hh:mm:ss", 0.6, t), "14:30:05");
        assert_eq!(
            date_time("m/d/yyyy h:mm", 45658.6, (2025, 1, 1, 14, 30, 0, 0)),
            "1/1/2025 14:30"
        );
        assert_eq!(date_time("mm:ss.0", 0.6, (1899, 12, 31, 0, 1, 2, 340)), "01:02.3");
        assert_eq!(date_time("[h]:mm:ss", 1.5, (1900, 1, 1, 12, 0, 0, 0)), "36:00:00");
        assert_eq!(date_time("General", 45658.0, jan1), "2025-01-01", "no date part: ISO");
        assert!(shows_fraction_of_second("mm:ss.00"));
        assert!(!shows_fraction_of_second("m/d/yyyy"));
    }
}
