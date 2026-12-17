//! `bulkren edit`: rename by editing a text list of names.

use anyhow::{bail, Context, Result};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Path as shown in the editor: relative to `base` when possible, `/`-separated.
pub fn display_path(p: &Path, base: &Path) -> String {
    let r = p.strip_prefix(base).unwrap_or(p);
    let s = r.to_string_lossy().replace('\\', "/");
    s.strip_prefix("./").unwrap_or(&s).to_string()
}

fn split_last(s: &str) -> (&str, &str) {
    match s.rfind('/') {
        Some(i) => (&s[..=i], &s[i + 1..]),
        None => ("", s),
    }
}

/// Compare the edited text with the original lines. Returns the new file
/// name for every line (None = unchanged). The folder part must not change
/// and the number of lines must match exactly.
pub fn parse_edited(orig: &[String], edited: &str) -> Result<Vec<Option<String>>> {
    let mut lines: Vec<&str> = edited.lines().map(|l| l.trim_end_matches('\r')).collect();
    while lines.last().is_some_and(|l| l.trim().is_empty()) && lines.len() > orig.len() {
        lines.pop();
    }
    if lines.len() != orig.len() {
        bail!(
            "the list had {} line(s) but now has {}; keep one line per file (don't delete or reorder lines)",
            orig.len(),
            lines.len()
        );
    }
    let mut out = Vec::with_capacity(orig.len());
    for (i, (o, n)) in orig.iter().zip(&lines).enumerate() {
        if *n == o.as_str() {
            out.push(None);
            continue;
        }
        let (odir, _) = split_last(o);
        let (ndir, nname) = split_last(n);
        if odir != ndir {
            bail!("line {}: the folder part changed ({odir:?} -> {ndir:?}); bulkren only renames, it doesn't move", i + 1);
        }
        if nname.trim().is_empty() {
            bail!("line {}: empty name for {o}", i + 1);
        }
        out.push(Some(nname.to_string()));
    }
    Ok(out)
}

/// Write the list to a temp file.
pub fn write_list(lines: &[String]) -> Result<PathBuf> {
    let mut f = tempfile::Builder::new()
        .prefix("bulkren-")
        .suffix(".txt")
        .tempfile()?;
    for l in lines {
        writeln!(f, "{l}")?;
    }
    let (_, path) = f.keep()?;
    Ok(path)
}

/// Open `$VISUAL`/`$EDITOR` (or `editor`) on the file and wait. With no
/// editor configured, print the path and wait for Enter (for GUI editors).
pub fn run_editor(path: &Path, editor: Option<String>) -> Result<()> {
    let ed = editor
        .or_else(|| std::env::var("VISUAL").ok())
        .or_else(|| std::env::var("EDITOR").ok())
        .filter(|e| !e.trim().is_empty());
    match ed {
        Some(cmd) => {
            let mut parts = cmd.split_whitespace();
            let prog = parts.next().unwrap();
            let status = Command::new(prog)
                .args(parts)
                .arg(path)
                .status()
                .with_context(|| format!("starting editor '{cmd}'"))?;
            if !status.success() {
                bail!("editor exited with {status}; nothing renamed");
            }
        }
        None => {
            eprintln!(
                "No $EDITOR set. Edit this file in any editor, save it, then press Enter here:"
            );
            eprintln!("  {}", path.display());
            let mut s = String::new();
            std::io::stdin().read_line(&mut s)?;
        }
    }
    Ok(())
}
