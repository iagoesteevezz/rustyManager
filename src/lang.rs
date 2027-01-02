//! The language of the interface: English until another is chosen. Each text is written in English and Spanish where it is
//! used; the others are tables in `assets/lang`, by the English text, that `build.rs` packs and that are opened when chosen.
use std::{cell::Cell, collections::HashMap, fmt::Display, sync::OnceLock};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    System,
    English,
    Spanish,
    French,
    German,
    Italian,
    Portuguese,
    Japanese,
    Chinese,
    Ukrainian,
}
use Lang::*;

/// Its code, and its name as it calls itself.
pub const LANGS: [(Lang, &str, &str); 9] = [
    (English, "en", "English"),
    (Spanish, "es", "Español"),
    (French, "fr", "Français"),
    (German, "de", "Deutsch"),
    (Italian, "it", "Italiano"),
    (Portuguese, "pt", "Português (Brasil)"),
    (Japanese, "ja", "日本語"),
    (Chinese, "zh", "简体中文"),
    (Ukrainian, "uk", "Українська"),
];

const PACKED: [&[u8]; 7] = [
    include_bytes!(concat!(env!("OUT_DIR"), "/fr.z")),
    include_bytes!(concat!(env!("OUT_DIR"), "/de.z")),
    include_bytes!(concat!(env!("OUT_DIR"), "/it.z")),
    include_bytes!(concat!(env!("OUT_DIR"), "/pt.z")),
    include_bytes!(concat!(env!("OUT_DIR"), "/ja.z")),
    include_bytes!(concat!(env!("OUT_DIR"), "/zh.z")),
    include_bytes!(concat!(env!("OUT_DIR"), "/uk.z")),
];

// Only the thread of the window shows texts. One per thread lets tests use several languages at once.
thread_local!(static CURRENT: Cell<Lang> = const { Cell::new(English) });

/// The language with that number in Windows.
fn of_windows(id: u16) -> Lang {
    // The language is in the low ten bits. Traditional Chinese is not here: better English than the wrong script.
    match id & 0x3FF {
        0x0A => Spanish,
        0x0C => French,
        0x07 => German,
        0x10 => Italian,
        0x16 => Portuguese,
        0x11 => Japanese,
        0x22 => Ukrainian,
        0x04 if matches!(id, 0x0804 | 0x1004) => Chinese,
        _ => English,
    }
}

pub fn set(lang: Lang) {
    CURRENT.set(if lang == System { of_windows(unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() }) } else { lang });
}

pub fn current() -> Lang {
    CURRENT.get()
}

fn table(lang: Lang) -> Option<&'static HashMap<String, String>> {
    static TABLES: [OnceLock<HashMap<String, String>>; 7] = [const { OnceLock::new() }; 7];
    let i = LANGS.iter().position(|l| l.0 == lang)?.checked_sub(2)?;
    Some(TABLES[i].get_or_init(|| miniz_oxide::inflate::decompress_to_vec(PACKED[i]).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default()))
}

pub fn tr(en: &'static str, es: &'static str) -> &'static str {
    match current() {
        English => en,
        Spanish => es,
        lang => table(lang).and_then(|t| t.get(en)).map_or(en, |s| s),
    }
}

/// A text with `{0}`, `{1}`… in it: each language puts them where it needs.
pub fn fill(text: &str, with: &[&dyn Display]) -> String {
    let mut out = String::new();
    let mut rest = text;
    // Once, from left to right: what is put in may have braces too, such as the name of a file.
    while let Some(at) = rest.find('{') {
        out += &rest[..at];
        let which = rest[at + 1..].split_once('}').and_then(|(n, after)| Some((with.get(n.parse::<usize>().ok()?)?, after)));
        match which {
            Some((value, after)) => {
                out += &value.to_string();
                rest = after;
            }
            None => {
                out.push('{');
                rest = &rest[at + 1..];
            }
        }
    }
    out + rest
}

/// Which of the three forms of a word goes with a number in Ukrainian: 1, 21 and 31; 2 to 4 and 22 to 24; the rest.
fn form(n: usize) -> usize {
    match (n % 10, n % 100) {
        (1, x) if x != 11 => 0,
        (2..=4, x) if !(12..=14).contains(&x) => 1,
        _ => 2,
    }
}

/// "1 file", "2 files". In Ukrainian the text for many has its three forms: "one|few|many".
pub fn count(n: usize, one: (&'static str, &'static str), many: (&'static str, &'static str)) -> String {
    let (en, es) = if current() != Ukrainian && (n == 1 || n == 0 && current() == French) { one } else { many };
    let word = tr(en, es);
    format!("{} {}", grouped(n), if current() == Ukrainian { word.split('|').nth(form(n)).unwrap_or(word) } else { word })
}

/// Whether decimals go after a comma.
fn comma() -> bool {
    !matches!(current(), English | Japanese | Chinese)
}

/// 12345 as "12,345", "12.345" or "12 345".
pub fn grouped(n: usize) -> String {
    let sign = match current() {
        French => '\u{202F}',
        Ukrainian => '\u{A0}',
        _ if comma() => '.',
        _ => ',',
    };
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(sign);
        }
        out.push(c);
    }
    out
}

/// A number already written with a point.
pub fn decimal(text: String) -> String {
    if comma() { text.replace('.', ",") } else { text }
}

pub fn date(y: u32, m: u32, d: u32) -> String {
    match current() {
        English => format!("{y}-{m:02}-{d:02}"),
        German | Ukrainian => format!("{d:02}.{m:02}.{y}"),
        Japanese | Chinese => format!("{y}/{m:02}/{d:02}"),
        _ => format!("{d:02}/{m:02}/{y}"),
    }
}

/// Bytes in the units Windows uses: 1 KB is 1024 bytes.
pub fn size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["bytes", "KB", "MB", "GB", "TB"];
    let (mut v, mut unit) = (bytes as f64, 0);
    // So that 1023.96 KB is not shown as 1024.0 KB.
    while v >= 1023.95 && unit < UNITS.len() - 1 {
        v /= 1024.;
        unit += 1;
    }
    let text = if unit == 0 || v >= 99.95 { format!("{v:.0}") } else { format!("{v:.1}") };
    let name = match current() {
        French => ["octets", "Ko", "Mo", "Go", "To"][unit],
        Ukrainian if unit == 0 => ["байт", "байти", "байтів"][form(bytes as usize)],
        Ukrainian => ["", "КБ", "МБ", "ГБ", "ТБ"][unit],
        _ => UNITS[unit],
    };
    format!("{} {name}", decimal(text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeMap, fs, path::Path};

    /// The code without the items marked `#[cfg(test)]`: their texts are samples, not the interface.
    fn strip_tests(source: &str) -> String {
        let mut out = String::new();
        let mut rest = source;
        while let Some(at) = rest.find("#[cfg(test)]") {
            out.push_str(&rest[..at]);
            let item = &rest[at..];
            let b = item.as_bytes();
            // Up to the `;` of `mod x;`, or to the brace that closes the first block.
            let (mut depth, mut i, mut in_str) = (0i32, 0, false);
            let end = loop {
                if i >= b.len() {
                    break b.len();
                }
                match b[i] {
                    b'\\' if in_str => i += 1,
                    b'"' => in_str = !in_str,
                    b'{' if !in_str => depth += 1,
                    b'}' if !in_str => {
                        depth -= 1;
                        if depth == 0 {
                            break i + 1;
                        }
                    }
                    b';' if !in_str && depth == 0 => break i + 1,
                    _ => {}
                }
                i += 1;
            };
            rest = &item[end..];
        }
        out.push_str(rest);
        out
    }

    /// Every pair of texts written in the code, as `tr` receives them: two string literals followed by
    /// a closing parenthesis, in `tr("…", "…")`, `("…", "…")` and `count`.
    fn pairs_in(source: &str) -> Vec<(String, String)> {
        #[derive(PartialEq)]
        #[derive(Clone)]
        enum Tok { Str(String), P(char), Other }
        let source = &strip_tests(source);
        let c: Vec<char> = source.chars().collect();
        let mut toks = vec![];
        let mut i = 0;
        while i < c.len() {
            match c[i] {
                '/' if c.get(i + 1) == Some(&'/') => while i < c.len() && c[i] != '\n' { i += 1 },
                '/' if c.get(i + 1) == Some(&'*') => {
                    i += 2;
                    while i + 1 < c.len() && !(c[i] == '*' && c[i + 1] == '/') { i += 1 }
                    i += 2;
                }
                'r' if (c.get(i + 1) == Some(&'"') || c.get(i + 1) == Some(&'#')) && !c.get(i.wrapping_sub(1)).is_some_and(|p| p.is_alphanumeric() || *p == '_') => {
                    let mut j = i + 1;
                    let mut hashes = 0;
                    while c.get(j) == Some(&'#') { hashes += 1; j += 1 }
                    if c.get(j) != Some(&'"') { i += 1; continue }
                    let start = j + 1;
                    let end_mark: Vec<char> = std::iter::once('"').chain(std::iter::repeat_n('#', hashes)).collect();
                    let mut k = start;
                    while k < c.len() && c[k..].iter().take(end_mark.len()).ne(end_mark.iter()) { k += 1 }
                    toks.push(Tok::Other);
                    i = k + end_mark.len();
                }
                '"' => {
                    let mut s = String::new();
                    i += 1;
                    while i < c.len() && c[i] != '"' {
                        if c[i] == '\\' {
                            i += 1;
                            match c[i] {
                                'n' => s.push('\n'),
                                't' => s.push('\t'),
                                'r' => s.push('\r'),
                                '0' => s.push('\0'),
                                'u' => {
                                    let close = (i..c.len()).find(|&k| c[k] == '}').unwrap();
                                    let hex: String = c[i + 2..close].iter().collect();
                                    s.push(char::from_u32(u32::from_str_radix(&hex, 16).unwrap()).unwrap());
                                    i = close;
                                }
                                '\n' => {
                                    while c.get(i + 1).is_some_and(|c| c.is_whitespace()) { i += 1 }
                                }
                                other => s.push(other),
                            }
                        } else {
                            s.push(c[i]);
                        }
                        i += 1;
                    }
                    i += 1;
                    toks.push(Tok::Str(s));
                }
                '\'' => {
                    // A character, or a lifetime.
                    if c.get(i + 1) == Some(&'\\') {
                        i += 2;
                        while i < c.len() && c[i] != '\'' { i += 1 }
                        i += 1;
                    } else if c.get(i + 2) == Some(&'\'') {
                        i += 3;
                    } else {
                        i += 1;
                    }
                    toks.push(Tok::Other);
                }
                ch if ch.is_whitespace() => i += 1,
                ch @ (',' | ')') => {
                    toks.push(Tok::P(ch));
                    i += 1;
                }
                _ => {
                    toks.push(Tok::Other);
                    i += 1;
                }
            }
        }
        // The comma after the last text of a call in several lines.
        toks = toks.iter().enumerate().filter(|(i, t)| !matches!((t, toks.get(i + 1)), (Tok::P(','), Some(Tok::P(')'))))).map(|(_, t)| t.clone()).collect();
        let mut out = vec![];
        for w in toks.windows(4) {
            if let [Tok::Str(a), Tok::P(','), Tok::Str(b), Tok::P(')')] = w
                && !a.is_empty()
            {
                out.push((a.clone(), b.clone()));
            }
        }
        out
    }

    fn sources() -> Vec<String> {
        fn walk(dir: &Path, out: &mut Vec<String>) {
            for p in fs::read_dir(dir).unwrap().flatten().map(|e| e.path()) {
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("tests.rs") && !p.ends_with("lang.rs") {
                    out.push(fs::read_to_string(&p).unwrap());
                }
            }
        }
        let mut out = vec![];
        walk(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")), &mut out);
        out
    }

    fn all_pairs() -> BTreeMap<String, String> {
        sources().iter().flat_map(|s| pairs_in(s)).filter(|(en, _)| is_text(en)).collect()
    }

    /// Not the names of files, keys and classes that also go in pairs.
    fn is_text(en: &str) -> bool {
        en.chars().any(char::is_alphabetic) && !NOT_TEXTS.contains(&en) && !en.contains(['\\', '_', '/']) && !en.starts_with("ms-")
    }
    const NOT_TEXTS: &[&str] = &[];

    #[test]
    fn numbers_are_short_and_grouped() {
        assert_eq!([0, 999, 1000, 1234567].map(grouped), ["0", "999", "1,000", "1,234,567"]);
        assert_eq!([0, 1023, 1024, 1536, 1048575, 5 << 30, 200 << 30].map(size), ["0 bytes", "1023 bytes", "1.0 KB", "1.5 KB", "1.0 MB", "5.0 GB", "200 GB"]);
        assert_eq!(count(1, ("file", "archivo"), ("files", "archivos")), "1 file");
        set(French);
        assert_eq!((size(1536), grouped(1000), date(2026, 3, 1)), ("1,5 Ko".into(), "1\u{202F}000".into(), "01/03/2026".into()));
        set(English);
    }

    #[test]
    fn ukrainian_has_three_forms() {
        set(Ukrainian);
        let files = |n| count(n, ("file", "archivo"), ("files", "archivos"));
        assert_eq!([0, 1, 2, 5, 11, 12, 21, 24, 111].map(files), ["0 файлів", "1 файл", "2 файли", "5 файлів", "11 файлів", "12 файлів", "21 файл", "24 файли", "111 файлів"]);
        assert_eq!((size(0), size(1536), grouped(1234567), date(2027, 1, 2)), ("0 байтів".into(), "1,5 КБ".into(), "1\u{A0}234\u{A0}567".into(), "02.01.2027".into()));
        // The text for many of each `count`, and no other: "|" would be seen in the window.
        let mut many = std::collections::BTreeSet::new();
        for source in sources() {
            for call in strip_tests(&source).split("count(").skip(1) {
                let pairs: Vec<&str> = call.lines().next().unwrap().split("(\"").collect();
                if pairs.len() > 2 && pairs[0].trim_end().ends_with(',') {
                    many.insert(pairs[2].split('"').next().unwrap().to_string());
                }
            }
        }
        let table = table(Ukrainian).unwrap();
        let three: std::collections::BTreeSet<_> = table.iter().filter(|(_, text)| text.contains('|')).map(|(en, text)| (en.clone(), text.split('|').count())).collect();
        assert_eq!(three, many.into_iter().map(|en| (en, 3)).collect());
        set(English);
    }

    #[test]
    fn what_is_put_in_a_text_is_not_read_again() {
        assert_eq!(fill("{1} of {0} {x}", &[&"{1}", &2]), "2 of {1} {x}");
        assert_eq!([0x0C0A, 0x0416, 0x0804, 0x0404, 0x0422, 0x0401].map(of_windows), [Spanish, Portuguese, Chinese, English, Ukrainian, English]);
    }

    /// Writes `target/lang/<code>.json` with the texts each table lacks, for translating.
    #[test]
    fn every_language_has_every_text() {
        let pairs = all_pairs();
        assert!(pairs.len() > 300, "{}", pairs.len());
        let marks = |s: &str| (0..4).map(|i| s.contains(&format!("{{{i}}}"))).collect::<Vec<_>>();
        let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/target/lang"));
        fs::create_dir_all(dir).unwrap();
        let mut problems = vec![];
        for (lang, code, _) in &LANGS[2..] {
            let table = table(*lang).unwrap();
            let missing: BTreeMap<_, _> = pairs.iter().filter(|(en, _)| !table.contains_key(*en)).collect();
            fs::write(dir.join(format!("{code}.json")), serde_json::to_string_pretty(&missing).unwrap()).unwrap();
            let stale: Vec<_> = table.keys().filter(|k| !pairs.contains_key(*k)).collect();
            let wrong: Vec<_> = table.iter().filter(|(en, text)| marks(en) != marks(text) || en.starts_with(' ') != text.starts_with(' ') || text.trim().is_empty()).collect();
            if !missing.is_empty() || !stale.is_empty() || !wrong.is_empty() {
                problems.push(format!("{code}: {} missing, stale {stale:?}, wrong {wrong:?}", missing.len()));
            }
        }
        assert!(problems.is_empty(), "{problems:#?}");
    }
}
