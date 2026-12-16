//! Filename parsing (series, issue number, year) and token-based renaming.

use regex::Regex;
use std::sync::OnceLock;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParsedName {
    pub series: String,
    pub number: String,
    pub year: Option<i64>,
    pub volume: Option<i64>,
    pub is_annual: bool,
    pub kind: String,
}

fn re(p: &str) -> Regex {
    Regex::new(p).unwrap()
}

/// Turns an issue number into a sortable value: "1" → 1, "1.5" → 1.5, "½" → 0.5, "-1" → -1, "1AU" → 1.01.
pub fn number_sort(n: &str) -> f64 {
    let t = n.trim().trim_start_matches('#');
    if t == "½" || t == "1/2" {
        return 0.5;
    }
    static R: OnceLock<Regex> = OnceLock::new();
    let r = R.get_or_init(|| re(r"^(-?\d+(?:\.\d+)?)(.*)$"));
    if let Some(c) = r.captures(t) {
        let base: f64 = c[1].parse().unwrap_or(0.0);
        let suffix = c[2].trim();
        if suffix.is_empty() {
            base
        } else {
            base + 0.01
                * (suffix
                    .bytes()
                    .next()
                    .unwrap_or(b'a')
                    .to_ascii_lowercase()
                    .saturating_sub(b'a') as f64
                    + 1.0)
                / 10.0
        }
    } else {
        0.0
    }
}

pub fn parse_filename(file_name: &str) -> ParsedName {
    static RES: OnceLock<Vec<Regex>> = OnceLock::new();
    let res = RES.get_or_init(|| {
        vec![
            re(r"\((\d{4})\)"),                                        // 0 year in brackets
            re(r"(?i)\b(?:v|vol\.?\s?|volume\s)(\d{1,4})\b"),          // 1 volume
            re(r"(?:^|\s)#?(-?\d+(?:\.\d+)?[a-zA-Z]{0,2}|½)(?:\s|$)"), // 2 issue number token
            re(r"[\(\[][^\)\]]*[\)\]]"),                               // 3 bracketed groups
            re(r"(?i)\bannual\b"),                                     // 4 annual
            re(r"(?i)\b(tpb|gn|hc|ogn|one[- ]?shot)\b"),               // 5 collected format
            re(r"(?i)\bof\s+\d+\b"),                                   // 6 "(1 of 4)" style
        ]
    });
    let stem = file_name.rsplit_once('.').map(|x| x.0).unwrap_or(file_name);
    let mut p = ParsedName::default();
    p.year = res[0]
        .captures(stem)
        .and_then(|c| c[1].parse().ok())
        .filter(|y| (1900..2100).contains(y));
    p.is_annual = res[4].is_match(stem);
    if let Some(c) = res[5].captures(stem) {
        p.kind = c[1].to_ascii_uppercase().replace(' ', "-");
    }
    let clean = res[3].replace_all(stem, " ").replace('_', " ");
    let clean = res[6].replace_all(&clean, " ").to_string();
    p.volume = res[1].captures(&clean).and_then(|c| c[1].parse().ok());
    let without_vol = res[1].replace_all(&clean, " ").to_string();
    // The issue number is the last numeric token.
    let mut last: Option<(usize, String)> = None;
    let padded = format!(" {} ", without_vol.trim());
    let mut start = 0;
    while let Some(m) = res[2].captures_at(&padded, start) {
        let g = m.get(1).unwrap();
        last = Some((g.start(), g.as_str().to_string()));
        start = g.end();
        if start >= padded.len() {
            break;
        }
    }
    let series_part = match &last {
        Some((pos, num)) => {
            p.number = num.trim_start_matches('0').to_string();
            if p.number.is_empty() || p.number.starts_with('.') {
                p.number = format!("0{}", p.number);
            }
            padded[..*pos].to_string()
        }
        None => padded.clone(),
    };
    let series = res[4].replace_all(&series_part, " ");
    let series = res[5].replace_all(&series, " ");
    p.series = series
        .trim()
        .trim_end_matches(['#', '-', '–', ','])
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if p.series.is_empty() {
        p.series = stem.to_string();
    }
    p
}

/// Removes leading articles for sorting ("The Walking Dead" → "Walking Dead, The").
pub fn sort_name(name: &str) -> String {
    for art in ["The ", "A ", "An "] {
        if let Some(rest) = name.strip_prefix(art) {
            return format!("{rest}, {}", art.trim());
        }
    }
    name.to_string()
}

pub struct TokenValues<'a> {
    pub series: &'a str,
    pub issue: &'a str,
    pub year: Option<i64>,
    pub volume: Option<i64>,
    pub publisher: &'a str,
    pub title: &'a str,
    pub month: &'a str,
    pub kind: &'a str,
    pub arc: &'a str,
    pub zero_pad: u8,
}

/// Fills a renaming template. Tokens: $Series $Issue $Year $VolumeN $Volume $Publisher $Title $Month $Type $Arc.
/// Empty brackets left behind by missing values are removed.
pub fn apply_template(template: &str, v: &TokenValues) -> String {
    let issue = if v
        .issue
        .chars()
        .next()
        .map(|c| c.is_ascii_digit())
        .unwrap_or(false)
        && v.zero_pad > 0
    {
        let (int, rest) = v.issue.split_at(
            v.issue
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(v.issue.len()),
        );
        format!("{:0>width$}{rest}", int, width = v.zero_pad as usize)
    } else {
        v.issue.to_string()
    };
    let mut s = template.to_string();
    let year = v.year.map(|y| y.to_string()).unwrap_or_default();
    let vol = v.volume.map(|n| format!("v{n}")).unwrap_or_default();
    let voln = v.volume.map(|n| n.to_string()).unwrap_or_default();
    // Longer tokens first so "$VolumeN" isn't eaten by "$Volume".
    for (k, val) in [
        ("$VolumeN", voln.as_str()),
        ("$Volume", vol.as_str()),
        ("$Series", v.series),
        ("$Issue", issue.as_str()),
        ("$Year", year.as_str()),
        ("$Publisher", v.publisher),
        ("$Title", v.title),
        ("$Month", v.month),
        ("$Type", v.kind),
        ("$Arc", v.arc),
    ] {
        s = s.replace(k, val);
    }
    static EMPTY: OnceLock<Regex> = OnceLock::new();
    let empty = EMPTY.get_or_init(|| re(r"\(\s*\)|\[\s*\]|\{\s*\}"));
    let s = empty.replace_all(&s, "");
    sanitize_path_component(&s.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Makes a string safe as a single file or folder name on every OS.
pub fn sanitize_path_component(s: &str) -> String {
    let mut out: String = s
        .chars()
        .map(|c| match c {
            '/' | '\\' => '-',
            ':' => ' ',
            '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = out.trim_end_matches(['.', ' ']).to_string();
    let upper = trimmed.to_ascii_uppercase();
    if ["CON", "PRN", "AUX", "NUL", "COM1", "LPT1"].contains(&upper.as_str()) {
        return format!("_{trimmed}");
    }
    if trimmed.is_empty() {
        "_".into()
    } else {
        trimmed
    }
}

/// Lower-case alphanumeric key used to match series names between sources.
pub fn match_key(name: &str) -> String {
    let lower = name.to_lowercase();
    let lower = lower
        .strip_prefix("the ")
        .unwrap_or(&lower)
        .replace('&', "and");
    lower.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Simple `*`/`?` wildcard matching used for scan exclusions.
pub fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let (mut pi, mut ti, mut star, mut mark) = (0usize, 0usize, None::<usize>, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_names() {
        let p = parse_filename("Saga 054 (2018) (Digital) (Zone-Empire).cbz");
        assert_eq!(
            (p.series.as_str(), p.number.as_str(), p.year),
            ("Saga", "54", Some(2018))
        );
        let p = parse_filename("The_Amazing_Spider-Man_v5_#12.5_(2019).cbr");
        assert_eq!(p.series, "The Amazing Spider-Man");
        assert_eq!(p.number, "12.5");
        assert_eq!(p.volume, Some(5));
        let p = parse_filename("Batman Annual 2 (2017).cbz");
        assert!(p.is_annual);
        assert_eq!(p.series, "Batman");
        assert_eq!(p.number, "2");
        let p = parse_filename("Paper Girls TPB (2016).cbz");
        assert_eq!(p.kind, "TPB");
        assert_eq!(p.series, "Paper Girls");
        let p = parse_filename("Watchmen 03 (of 12).cbz");
        assert_eq!(p.number, "3");
        let p = parse_filename("2000 AD 0000.cbz");
        assert_eq!(p.number, "0");
    }

    #[test]
    fn sorts_numbers() {
        assert!(number_sort("1") < number_sort("1.5"));
        assert!(number_sort("1.5") < number_sort("2"));
        assert!(number_sort("-1") < number_sort("0"));
        assert_eq!(number_sort("½"), 0.5);
        assert!(number_sort("10") > number_sort("9"));
    }

    #[test]
    fn templates() {
        let v = TokenValues {
            series: "Saga",
            issue: "7",
            year: Some(2012),
            volume: None,
            publisher: "Image",
            title: "",
            month: "",
            kind: "",
            arc: "",
            zero_pad: 3,
        };
        assert_eq!(
            apply_template("$Series $Issue ($Year)", &v),
            "Saga 007 (2012)"
        );
        assert_eq!(apply_template("$Series $Volume ($Year)", &v), "Saga (2012)");
        let v2 = TokenValues {
            series: "What If?: Yes/No",
            issue: "1.5",
            year: None,
            volume: Some(2),
            publisher: "",
            title: "",
            month: "",
            kind: "",
            arc: "",
            zero_pad: 2,
        };
        assert_eq!(
            apply_template("$Series $Issue ($Year) $Volume", &v2),
            "What If_ Yes-No 01.5 v2"
        );
    }

    #[test]
    fn wildcards() {
        assert!(wildcard_match(".*", ".hidden"));
        assert!(wildcard_match("@eaDir", "@eadir"));
        assert!(wildcard_match("*scan?", "my scans"));
        assert!(!wildcard_match("tmp*", "a tmp"));
        assert_eq!(match_key("The Amazing Spider-Man"), "amazingspiderman");
        assert_eq!(sort_name("The Boys"), "Boys, The");
    }
}
