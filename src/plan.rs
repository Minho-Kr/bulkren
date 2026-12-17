//! Rename plans: validation (collisions, never overwrite), safe execution of
//! chains and cycles through temporary names, and the undo journal.

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Op {
    pub from: PathBuf,
    pub to: PathBuf,
}

/// Identity of an existing file, used to recognise "the target is one of our
/// own sources" and case-only renames on case-insensitive file systems.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum FileKey {
    #[cfg(unix)]
    Inode(u64, u64),
    #[allow(dead_code)]
    Path(String),
}

fn file_key(p: &Path) -> Option<FileKey> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let m = std::fs::symlink_metadata(p).ok()?;
        Some(FileKey::Inode(m.dev(), m.ino()))
    }
    #[cfg(not(unix))]
    {
        let c = p.canonicalize().ok()?;
        Some(FileKey::Path(c.to_string_lossy().to_lowercase()))
    }
}

/// A target compared case-insensitively, so two names that differ only by
/// case count as a collision on every platform.
fn fold(p: &Path) -> String {
    p.to_string_lossy().to_lowercase()
}

/// Problems that block the plan, as (op index, message).
pub fn validate(ops: &[Op]) -> Vec<(usize, String)> {
    let mut problems = Vec::new();
    let sources: HashSet<FileKey> = ops.iter().filter_map(|o| file_key(&o.from)).collect();
    let mut targets: HashMap<String, usize> = HashMap::new();
    for (i, op) in ops.iter().enumerate() {
        if !op.from.exists() && !op.from.is_symlink() {
            problems.push((i, format!("{} no longer exists", op.from.display())));
            continue;
        }
        if let Some(&j) = targets.get(&fold(&op.to)) {
            problems.push((i, format!("same new name as {}", ops[j].from.display())));
            continue;
        }
        targets.insert(fold(&op.to), i);
        if op.to.exists() || op.to.is_symlink() {
            let own = file_key(&op.to).is_some_and(|k| sources.contains(&k));
            if !own {
                problems.push((
                    i,
                    format!("{} already exists (never overwritten)", op.to.display()),
                ));
            }
        }
    }
    problems
}

fn temp_name(from: &Path, i: usize) -> PathBuf {
    let dir = from.parent().unwrap_or(Path::new("."));
    let mut n = 0;
    loop {
        let p = dir.join(format!(".bulkren-{}-{i}-{n}.tmp", std::process::id()));
        if !p.exists() {
            return p;
        }
        n += 1;
    }
}

fn rename_no_clobber(a: &Path, b: &Path) -> Result<()> {
    if b.exists() || b.is_symlink() {
        bail!("{} appeared during the rename; stopping", b.display());
    }
    std::fs::rename(a, b).with_context(|| format!("renaming {} -> {}", a.display(), b.display()))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalOp {
    pub from: PathBuf,
    pub to: PathBuf,
    pub tmp: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Journal {
    pub version: u32,
    pub created: String,
    pub cwd: PathBuf,
    /// "in-progress", "applied" or "undone"
    pub status: String,
    pub ops: Vec<JournalOp>,
}

pub struct JournalStore {
    pub dir: PathBuf,
}

impl JournalStore {
    /// `$BULKREN_JOURNAL_DIR`, else the per-user state folder.
    pub fn default_location() -> JournalStore {
        if let Some(d) = std::env::var_os("BULKREN_JOURNAL_DIR") {
            return JournalStore {
                dir: PathBuf::from(d),
            };
        }
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from);
        let base = if cfg!(windows) {
            std::env::var_os("LOCALAPPDATA").map(PathBuf::from).or(home)
        } else if cfg!(target_os = "macos") {
            home.map(|h| h.join("Library").join("Application Support"))
        } else {
            std::env::var_os("XDG_STATE_HOME")
                .map(PathBuf::from)
                .or_else(|| home.map(|h| h.join(".local").join("state")))
        };
        JournalStore {
            dir: base
                .unwrap_or_else(|| PathBuf::from("."))
                .join("bulkren")
                .join("journal"),
        }
    }

    fn save(&self, path: &Path, j: &Journal) -> Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let tmp = path.with_extension("json.part");
        std::fs::write(&tmp, serde_json::to_string_pretty(j)?)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    /// Journals, newest first.
    pub fn list(&self) -> Result<Vec<(PathBuf, Journal)>> {
        let mut v = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&self.dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().is_some_and(|x| x == "json") {
                    if let Ok(j) = serde_json::from_str::<Journal>(&std::fs::read_to_string(&p)?) {
                        v.push((p, j));
                    }
                }
            }
        }
        v.sort_by(|a, b| b.0.cmp(&a.0));
        Ok(v)
    }
}

fn now_stamp() -> (String, String) {
    let now = chrono::Local::now();
    (
        now.format("%Y%m%dT%H%M%S%.6f").to_string(),
        now.to_rfc3339(),
    )
}

/// Execute a validated plan. Every source is first moved to a unique
/// temporary name in its own folder, then to its target, so chains and
/// cycles (a->b, b->a) work and nothing is overwritten. On failure the
/// files that were moved are put back.
pub fn execute(ops: &[Op], journal: Option<&JournalStore>) -> Result<Option<PathBuf>> {
    let problems = validate(ops);
    if let Some((i, msg)) = problems.first() {
        bail!("{}: {msg}", ops[*i].from.display());
    }
    let jops: Vec<JournalOp> = ops
        .iter()
        .enumerate()
        .map(|(i, o)| JournalOp {
            from: abs(&o.from),
            to: abs(&o.to),
            tmp: abs(&temp_name(&o.from, i)),
        })
        .collect();
    let (stamp, created) = now_stamp();
    let mut jr = Journal {
        version: 1,
        created,
        cwd: std::env::current_dir().unwrap_or_default(),
        status: "in-progress".into(),
        ops: jops.clone(),
    };
    let jpath = match journal {
        Some(s) => {
            let p = s.dir.join(format!("{stamp}.json"));
            s.save(&p, &jr).context("writing undo journal")?;
            Some(p)
        }
        None => None,
    };
    // phase 1: sources -> temporary names
    for (i, o) in jops.iter().enumerate() {
        if let Err(e) = rename_no_clobber(&o.from, &o.tmp) {
            for d in jops[..i].iter().rev() {
                let _ = std::fs::rename(&d.tmp, &d.from);
            }
            discard(journal, jpath.as_deref());
            return Err(e);
        }
    }
    // phase 2: temporary names -> targets
    for (i, o) in jops.iter().enumerate() {
        if let Err(e) = rename_no_clobber(&o.tmp, &o.to) {
            for d in jops[..i].iter().rev() {
                let _ = std::fs::rename(&d.to, &d.tmp);
            }
            for d in jops.iter().rev() {
                let _ = rename_no_clobber(&d.tmp, &d.from);
            }
            discard(journal, jpath.as_deref());
            return Err(e.context("rolled back; no files were renamed"));
        }
    }
    if let (Some(s), Some(p)) = (journal, &jpath) {
        jr.status = "applied".into();
        s.save(p, &jr)?;
    }
    Ok(jpath)
}

fn discard(store: Option<&JournalStore>, p: Option<&Path>) {
    if let (Some(_), Some(p)) = (store, p) {
        let _ = std::fs::remove_file(p);
    }
}

fn abs(p: &Path) -> PathBuf {
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|c| c.join(p))
            .unwrap_or_else(|_| p.to_path_buf())
    }
}

/// The reverse plan for the newest journal that is not yet undone. Also
/// recovers runs interrupted between the two phases (files left on temp names).
pub fn undo_plan(j: &Journal) -> (Vec<Op>, Vec<String>) {
    let mut ops = Vec::new();
    let mut notes = Vec::new();
    for o in &j.ops {
        if o.to.exists() {
            ops.push(Op {
                from: o.to.clone(),
                to: o.from.clone(),
            });
        } else if o.tmp.exists() {
            ops.push(Op {
                from: o.tmp.clone(),
                to: o.from.clone(),
            });
        } else {
            notes.push(format!(
                "{} is gone; can't restore {}",
                o.to.display(),
                o.from.display()
            ));
        }
    }
    (ops, notes)
}

/// Undo the newest applied run. Returns the ops that were reverted.
pub fn undo_last(store: &JournalStore, apply: bool) -> Result<(PathBuf, Vec<Op>, Vec<String>)> {
    let list = store.list()?;
    let Some((path, mut j)) = list.into_iter().find(|(_, j)| j.status != "undone") else {
        bail!("nothing to undo (journal folder: {})", store.dir.display());
    };
    let (ops, notes) = undo_plan(&j);
    if apply {
        execute(&ops, None)?;
        j.status = "undone".into();
        store.save(&path, &j)?;
    }
    Ok((path, ops, notes))
}

/// Mark a journal as undone so the next `undo` goes one run further back.
pub fn mark_undone(store: &JournalStore, path: &Path) -> Result<()> {
    let mut j: Journal = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    j.status = "undone".into();
    store.save(path, &j)
}
