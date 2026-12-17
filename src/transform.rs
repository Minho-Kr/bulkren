//! Turning an old file name into a new one.

use crate::media;
use crate::template::{split_name, Ctx, Template};
use anyhow::{bail, Result};
use chrono::{DateTime, Local};
use regex::Regex;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Case {
    Lower,
    Upper,
    Title,
    Snake,
    Kebab,
    Camel,
}

/// Split into words on separators and lower->Upper / letter<->digit boundaries.
pub fn words(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut prev: Option<char> = None;
    for c in s.chars() {
        if c.is_whitespace() || c == '_' || c == '-' || c == '.' {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            prev = None;
            continue;
        }
        if let Some(p) = prev {
            let boundary = (p.is_lowercase() && c.is_uppercase())
                || (p.is_alphabetic() && c.is_ascii_digit())
                || (p.is_ascii_digit() && c.is_alphabetic());
            if boundary && !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        }
        cur.push(c);
        prev = Some(c);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn capitalize(w: &str) -> String {
    let mut c = w.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
        None => String::new(),
    }
}

pub fn apply_case(s: &str, case: Case) -> String {
    match case {
        Case::Lower => s.to_lowercase(),
        Case::Upper => s.to_uppercase(),
        Case::Title => {
            // keep the original separators, capitalise each word
            let mut out = String::new();
            let mut start = true;
            for c in s.chars() {
                if c.is_whitespace() || c == '_' || c == '-' || c == '.' {
                    start = true;
                    out.push(c);
                } else if start {
                    out.extend(c.to_uppercase());
                    start = false;
                } else {
                    out.extend(c.to_lowercase());
                }
            }
            out
        }
        Case::Snake => words(s)
            .iter()
            .map(|w| w.to_lowercase())
            .collect::<Vec<_>>()
            .join("_"),
        Case::Kebab => words(s)
            .iter()
            .map(|w| w.to_lowercase())
            .collect::<Vec<_>>()
            .join("-"),
        Case::Camel => {
            let ws = words(s);
            ws.iter()
                .enumerate()
                .map(|(i, w)| {
                    if i == 0 {
                        w.to_lowercase()
                    } else {
                        capitalize(w)
                    }
                })
                .collect()
        }
    }
}

/// Make a name safe on Windows, macOS and Linux and keep it in its folder.
pub fn sanitize(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | '<' | '>' | ':' | '"' | '|' | '?' | '*') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let s = s.trim();
    let t = s.trim_end_matches(['.', ' ']);
    if t.is_empty() {
        s.to_string()
    } else {
        t.to_string()
    }
}

/// ASCII transliteration (é -> e, 東京 -> Dong Jing) keeping it file-name safe.
pub fn to_ascii(name: &str) -> String {
    let tidy = |s: &str| {
        deunicode::deunicode_with_tofu(s, "_")
            .split(' ')
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let (stem, ext) = split_name(name);
    if ext.is_empty() {
        tidy(stem)
    } else {
        format!("{}.{}", tidy(stem), tidy(ext))
    }
}

#[derive(Debug, Default)]
pub struct Transform {
    pub template: Option<Template>,
    pub find: Option<Regex>,
    pub replace: Option<Template>,
    /// Apply --find to the whole file name instead of the stem.
    pub whole: bool,
    pub case: Option<Case>,
    pub lower_ext: bool,
    pub spaces: Option<String>,
    pub ascii: bool,
    pub start: i64,
    pub step: i64,
    pub exif_fallback_mtime: bool,
}

impl Transform {
    pub fn validate(&self) -> Result<()> {
        if self.find.is_some() != self.replace.is_some() {
            bail!("--find and --replace go together");
        }
        Ok(())
    }

    fn uses(&self, key: &str) -> bool {
        self.template.as_ref().is_some_and(|t| t.uses(key))
            || self.replace.as_ref().is_some_and(|t| t.uses(key))
    }

    /// New file name for `path`, the `index`-th selected file (0-based).
    pub fn new_name(&self, path: &Path, index: usize, now: DateTime<Local>) -> Result<String> {
        let old = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let want_exif = self.uses("exif_date");
        let want_dims = self.uses("width") || self.uses("height");
        let mut info = if want_exif || want_dims {
            Some(media::load(path, want_exif, want_dims))
        } else {
            None
        };
        if want_exif && self.exif_fallback_mtime {
            if let Some(i) = info.as_mut() {
                if i.exif_date.is_none() {
                    let m = std::fs::metadata(path)?.modified()?;
                    i.exif_date = Some(DateTime::<Local>::from(m).naive_local());
                }
            }
        }
        let ctx = Ctx {
            path,
            counter: self.start + self.step * index as i64,
            now,
            media: info,
        };
        let mut name = match &self.template {
            Some(t) => t.render(&ctx, false)?,
            None => old.clone(),
        };
        if let (Some(re), Some(rep)) = (&self.find, &self.replace) {
            let rep = rep.render(&ctx, true)?;
            if self.whole {
                name = re.replace_all(&name, rep.as_str()).into_owned();
            } else {
                let (stem, ext) = split_name(&name);
                let stem = re.replace_all(stem, rep.as_str()).into_owned();
                name = if ext.is_empty() {
                    stem
                } else {
                    format!("{stem}.{ext}")
                };
            }
        }
        if self.case.is_some() || self.lower_ext {
            let (stem, ext) = split_name(&name);
            let stem = match self.case {
                Some(c) => apply_case(stem, c),
                None => stem.to_string(),
            };
            let ext = if self.lower_ext {
                ext.to_lowercase()
            } else {
                ext.to_string()
            };
            name = if ext.is_empty() {
                stem
            } else {
                format!("{stem}.{ext}")
            };
        }
        if let Some(rep) = &self.spaces {
            let mut out = String::new();
            let mut in_ws = false;
            for c in name.chars() {
                if c.is_whitespace() {
                    if !in_ws {
                        out.push_str(rep);
                    }
                    in_ws = true;
                } else {
                    out.push(c);
                    in_ws = false;
                }
            }
            name = out;
        }
        if self.ascii {
            name = to_ascii(&name);
        }
        let name = sanitize(&name);
        if name.is_empty() || name == "." || name == ".." {
            bail!("new name for {old} is empty");
        }
        Ok(name)
    }
}
