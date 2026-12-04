//! CHANGELOG.md as release entries for the Changelog tab (`changelog.ts`).

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Entry {
    /// `None` for the Unreleased section.
    pub version: Option<String>,
    pub date: Option<String>,
    pub headline: String,
    pub groups: Vec<(String, Vec<String>)>,
}

/// Splits CHANGELOG.md into entries, newest first. Bold headline lines under
/// a version become its headline; `### ` starts a group; `- ` is an item.
pub fn parse(text: &str) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    for line in text.lines().map(str::trim_end) {
        if let Some(h) = line.strip_prefix("## ") {
            let h = h.replace(['[', ']'], "");
            let mut entry = Entry::default();
            if !h.eq_ignore_ascii_case("unreleased") {
                let mut parts = h.splitn(2, [' ']);
                entry.version = parts.next().map(str::to_string);
                entry.date = parts
                    .next()
                    .map(|d| {
                        d.trim_start_matches(['-', '—', '–', ' '])
                            .trim()
                            .to_string()
                    })
                    .filter(|d| !d.is_empty());
            }
            out.push(entry);
        } else if let Some(entry) = out.last_mut() {
            if let Some(h) = line.strip_prefix("### ") {
                entry.groups.push((h.trim().to_string(), Vec::new()));
            } else if let Some(item) = line.strip_prefix("- ") {
                match entry.groups.last_mut() {
                    Some(g) => g.1.push(item.trim().to_string()),
                    None => entry
                        .groups
                        .push((String::new(), vec![item.trim().to_string()])),
                }
            } else if line.starts_with("  ") && !line.trim().is_empty() {
                // Wrapped continuation of the previous item.
                if let Some(last) = entry.groups.last_mut().and_then(|g| g.1.last_mut()) {
                    last.push(' ');
                    last.push_str(line.trim());
                }
            } else if entry.groups.is_empty() && !line.trim().is_empty() {
                let t = line.trim().trim_matches('*');
                if entry.headline.is_empty() {
                    entry.headline = t.to_string();
                }
            }
        }
    }
    out.retain(|e| !e.groups.is_empty());
    out
}

/// `2026-12-02` as `Dec 2, 2026`; anything else unchanged.
pub fn pretty_date(iso: &str) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let p: Vec<&str> = iso.split('-').collect();
    match (
        p.first(),
        p.get(1).and_then(|m| m.parse::<usize>().ok()),
        p.get(2).and_then(|d| d.parse::<u32>().ok()),
    ) {
        (Some(y), Some(m @ 1..=12), Some(d)) if p.len() == 3 => {
            format!("{} {d}, {y}", MONTHS[m - 1])
        }
        _ => iso.to_string(),
    }
}

/// Inline marks: `(text, bold, code)` runs for `**bold**` and `` `code` ``.
pub fn inline(text: &str) -> Vec<(String, bool, bool)> {
    let mut out = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let bold = rest.find("**");
        let code = rest.find('`');
        let (at, mark) = match (bold, code) {
            (Some(b), Some(c)) if c < b => (c, "`"),
            (Some(b), _) => (b, "**"),
            (None, Some(c)) => (c, "`"),
            (None, None) => break,
        };
        let after = &rest[at + mark.len()..];
        let Some(end) = after.find(mark) else { break };
        if at > 0 {
            out.push((rest[..at].to_string(), false, false));
        }
        out.push((after[..end].to_string(), mark == "**", mark == "`"));
        rest = &after[end + mark.len()..];
    }
    if !rest.is_empty() {
        out.push((rest.to_string(), false, false));
    }
    out
}

/// Tour text marks: `[[Key]]`, `**bold**` and `` `code` `` as `(text, mark)` runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    Plain,
    Bold,
    Code,
    Key,
}

pub fn rich(text: &str) -> Vec<(String, Mark)> {
    let mut out = Vec::new();
    let mut rest = text;
    loop {
        let found = [
            ("**", "**", Mark::Bold),
            ("`", "`", Mark::Code),
            ("[[", "]]", Mark::Key),
        ]
        .into_iter()
        .filter_map(|(open, close, mark)| rest.find(open).map(|at| (at, open, close, mark)))
        .min_by_key(|m| m.0);
        let Some((at, open, close, mark)) = found else {
            break;
        };
        let after = &rest[at + open.len()..];
        let Some(end) = after.find(close) else { break };
        if at > 0 {
            out.push((rest[..at].to_string(), Mark::Plain));
        }
        out.push((after[..end].to_string(), mark));
        rest = &after[end + close.len()..];
    }
    if !rest.is_empty() {
        out.push((rest.to_string(), Mark::Plain));
    }
    out
}
