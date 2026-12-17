//! Name templates: `{name}`, `{ext}`, `{.ext}`, `{n:03}`, `{date:%Y}`, `{parent}`,
//! `{mtime:%Y-%m-%d}`, `{exif_date}`, `{width}`, `{height}`, `{size}`, `{filename}`.

use crate::media;
use anyhow::{anyhow, bail, Result};
use chrono::format::{Item, StrftimeItems};
use chrono::{DateTime, Local, NaiveDateTime};
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
enum Piece {
    Lit(String),
    Var { key: String, spec: Option<String> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    pieces: Vec<Piece>,
}

pub const KEYS: &[&str] = &[
    "name",
    "ext",
    ".ext",
    "filename",
    "parent",
    "n",
    "date",
    "mtime",
    "exif_date",
    "width",
    "height",
    "size",
];

fn check_strftime(fmt: &str) -> Result<()> {
    if StrftimeItems::new(fmt).any(|i| matches!(i, Item::Error)) {
        bail!("invalid date format '{fmt}'");
    }
    Ok(())
}

/// `03` -> zero padded to 3, `3` -> space-free minimum width 3 (padded with zeros
/// only when the spec starts with 0, otherwise left as is).
fn format_counter(n: i64, spec: Option<&str>) -> Result<String> {
    let Some(spec) = spec else {
        return Ok(n.to_string());
    };
    let width: usize = spec
        .trim_start_matches('0')
        .parse()
        .map_err(|_| anyhow!("bad counter spec '{spec}'"))?;
    Ok(if spec.starts_with('0') {
        format!("{n:0width$}")
    } else {
        format!("{n:width$}")
    })
}

impl Template {
    pub fn parse(s: &str) -> Result<Template> {
        let mut pieces = Vec::new();
        let mut lit = String::new();
        let mut chars = s.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                // `${1}` / `${name}` are regex capture references: keep them as text
                '$' if chars.peek() == Some(&'{') => {
                    lit.push('$');
                    for c in chars.by_ref() {
                        lit.push(c);
                        if c == '}' {
                            break;
                        }
                    }
                }
                '{' if chars.peek() == Some(&'{') => {
                    chars.next();
                    lit.push('{');
                }
                '}' if chars.peek() == Some(&'}') => {
                    chars.next();
                    lit.push('}');
                }
                '{' => {
                    let mut inner = String::new();
                    loop {
                        match chars.next() {
                            Some('}') => break,
                            Some(c) => inner.push(c),
                            None => bail!("unclosed '{{' in template '{s}'"),
                        }
                    }
                    let (key, spec) = match inner.split_once(':') {
                        Some((k, sp)) => (k.trim().to_string(), Some(sp.to_string())),
                        None => (inner.trim().to_string(), None),
                    };
                    if !KEYS.contains(&key.as_str()) {
                        bail!("unknown placeholder {{{key}}} (known: {})", KEYS.join(", "));
                    }
                    match (key.as_str(), &spec) {
                        ("n", Some(sp)) => {
                            format_counter(0, Some(sp))?;
                        }
                        ("date" | "mtime" | "exif_date", Some(sp)) => check_strftime(sp)?,
                        (_, Some(sp)) if key != "n" => {
                            bail!("{{{key}}} takes no format (got ':{sp}')")
                        }
                        _ => {}
                    }
                    if !lit.is_empty() {
                        pieces.push(Piece::Lit(std::mem::take(&mut lit)));
                    }
                    pieces.push(Piece::Var { key, spec });
                }
                '}' => bail!("unmatched '}}' in template '{s}' (use '}}}}' for a literal brace)"),
                c => lit.push(c),
            }
        }
        if !lit.is_empty() {
            pieces.push(Piece::Lit(lit));
        }
        Ok(Template { pieces })
    }

    pub fn uses(&self, key: &str) -> bool {
        self.pieces
            .iter()
            .any(|p| matches!(p, Piece::Var { key: k, .. } if k == key))
    }

    /// Render for a file. With `escape_dollar`, values have `$` doubled so the
    /// result can be used as a regex replacement string.
    pub fn render(&self, ctx: &Ctx, escape_dollar: bool) -> Result<String> {
        let mut out = String::new();
        for p in &self.pieces {
            match p {
                Piece::Lit(s) => out.push_str(s),
                Piece::Var { key, spec } => {
                    let v = ctx.value(key, spec.as_deref())?;
                    out.push_str(&if escape_dollar {
                        v.replace('$', "$$")
                    } else {
                        v
                    });
                }
            }
        }
        Ok(out)
    }
}

/// Split a file name into stem and extension like `Path::file_stem`.
pub fn split_name(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(0) | None => (name, ""),
        Some(i) => (&name[..i], &name[i + 1..]),
    }
}

/// Everything a template may need about one file.
pub struct Ctx<'a> {
    pub path: &'a Path,
    pub counter: i64,
    pub now: DateTime<Local>,
    pub media: Option<media::MediaInfo>,
}

fn fmt_dt(dt: NaiveDateTime, spec: Option<&str>, default: &str) -> String {
    dt.format(spec.unwrap_or(default)).to_string()
}

impl Ctx<'_> {
    fn value(&self, key: &str, spec: Option<&str>) -> Result<String> {
        let name = self
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let (stem, ext) = split_name(&name);
        let media = || {
            self.media
                .as_ref()
                .ok_or_else(|| anyhow!("internal: media info not loaded"))
        };
        Ok(match key {
            "name" => stem.to_string(),
            "ext" => ext.to_string(),
            ".ext" => {
                if ext.is_empty() {
                    String::new()
                } else {
                    format!(".{ext}")
                }
            }
            "filename" => name.clone(),
            "parent" => self
                .path
                .canonicalize()
                .ok()
                .and_then(|p| {
                    p.parent()
                        .and_then(|p| p.file_name())
                        .map(|n| n.to_string_lossy().into_owned())
                })
                .unwrap_or_default(),
            "n" => format_counter(self.counter, spec)?,
            "date" => fmt_dt(self.now.naive_local(), spec, "%Y-%m-%d"),
            "mtime" => {
                let m = std::fs::metadata(self.path)?.modified()?;
                fmt_dt(DateTime::<Local>::from(m).naive_local(), spec, "%Y-%m-%d")
            }
            "exif_date" => match media()?.exif_date {
                Some(d) => fmt_dt(d, spec, "%Y%m%d_%H%M%S"),
                None => bail!("no EXIF date in {}", self.path.display()),
            },
            "width" | "height" => match media()?.dims {
                Some((w, h)) => (if key == "width" { w } else { h }).to_string(),
                None => bail!("can't read image size of {}", self.path.display()),
            },
            "size" => std::fs::metadata(self.path)?.len().to_string(),
            _ => bail!("unknown placeholder {key}"),
        })
    }
}
