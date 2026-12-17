//! Choosing which files to rename.

use anyhow::{bail, Context, Result};
use globset::{Glob, GlobSet, GlobSetBuilder};
use std::cmp::Ordering;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum, Default)]
pub enum SortBy {
    /// Natural order of the path (img2 before img10)
    #[default]
    Name,
    /// Oldest modification time first
    Mtime,
    /// Keep the order of the arguments / directory listing
    None,
}

#[derive(Debug, Default, Clone)]
pub struct Selection {
    pub recursive: bool,
    pub globs: Vec<String>,
    pub include_dirs: bool,
    pub dirs_only: bool,
    pub hidden: bool,
    pub sort: SortBy,
}

/// Compare strings with embedded numbers by value.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut ai, mut bi) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(c) = ai.peek().copied().filter(char::is_ascii_digit) {
                    na.push(c);
                    ai.next();
                }
                let mut nb = String::new();
                while let Some(c) = bi.peek().copied().filter(char::is_ascii_digit) {
                    nb.push(c);
                    bi.next();
                }
                let (ta, tb) = (na.trim_start_matches('0'), nb.trim_start_matches('0'));
                let o = ta
                    .len()
                    .cmp(&tb.len())
                    .then(ta.cmp(tb))
                    .then(na.len().cmp(&nb.len()));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(x), Some(y)) => {
                let o = x.to_lowercase().cmp(y.to_lowercase()).then(x.cmp(&y));
                if o != Ordering::Equal {
                    return o;
                }
                ai.next();
                bi.next();
            }
        }
    }
}

fn is_hidden(p: &Path) -> bool {
    p.file_name()
        .is_some_and(|n| n.to_string_lossy().starts_with('.'))
}

impl Selection {
    fn globset(&self) -> Result<Option<GlobSet>> {
        if self.globs.is_empty() {
            return Ok(None);
        }
        let mut b = GlobSetBuilder::new();
        for g in &self.globs {
            b.add(Glob::new(g).with_context(|| format!("bad --glob {g}"))?);
        }
        Ok(Some(b.build()?))
    }

    fn wanted(&self, p: &Path, is_dir: bool, gs: &Option<GlobSet>) -> bool {
        if is_dir && !(self.include_dirs || self.dirs_only) || !is_dir && self.dirs_only {
            return false;
        }
        match gs {
            Some(g) => p.file_name().is_some_and(|n| g.is_match(n)),
            None => true,
        }
    }

    /// Expand the arguments into a sorted, de-duplicated list of paths.
    pub fn collect(&self, args: &[PathBuf]) -> Result<Vec<PathBuf>> {
        let gs = self.globset()?;
        let mut out: Vec<PathBuf> = Vec::new();
        // (path, came from a glob pattern)
        let mut expanded: Vec<(PathBuf, bool)> = Vec::new();
        for a in args {
            let s = a.to_string_lossy();
            if !a.exists() && s.contains(['*', '?', '[']) {
                let mut n = 0;
                for p in glob::glob(&s)
                    .with_context(|| format!("bad pattern {s}"))?
                    .flatten()
                {
                    expanded.push((p, true));
                    n += 1;
                }
                if n == 0 {
                    bail!("no files match {s}");
                }
            } else if !a.exists() {
                bail!("{} does not exist", a.display());
            } else {
                expanded.push((a.clone(), false));
            }
        }
        for (a, from_glob) in expanded {
            // a folder named on the command line means "its contents"
            if a.is_dir() && !from_glob {
                let depth = if self.recursive { usize::MAX } else { 1 };
                let walker = walkdir::WalkDir::new(&a)
                    .min_depth(1)
                    .max_depth(depth)
                    .into_iter();
                let hidden = self.hidden;
                for e in walker.filter_entry(move |e| hidden || !is_hidden(e.path())) {
                    let e = e?;
                    if self.wanted(e.path(), e.file_type().is_dir(), &gs) {
                        out.push(e.into_path());
                    }
                }
            } else if self.wanted(&a, a.is_dir(), &gs) {
                out.push(a);
            }
        }
        let mut seen = std::collections::HashSet::new();
        out.retain(|p| seen.insert(p.clone()));
        match self.sort {
            SortBy::Name => {
                out.sort_by(|a, b| natural_cmp(&a.to_string_lossy(), &b.to_string_lossy()))
            }
            SortBy::Mtime => {
                out.sort_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
            }
            SortBy::None => {}
        }
        // renaming a folder and something inside it in one run would break paths
        for d in out.iter().filter(|p| p.is_dir()) {
            if let Some(inner) = out.iter().find(|p| *p != d && p.starts_with(d)) {
                bail!(
                    "{} and {} are both selected; rename folders and their contents in separate runs",
                    d.display(),
                    inner.display()
                );
            }
        }
        Ok(out)
    }
}
