use anyhow::{bail, Result};
use bulkren::edit;
use bulkren::plan::{self, JournalStore, Op};
use bulkren::select::{Selection, SortBy};
use bulkren::template::Template;
use bulkren::transform::{Case, Transform};
use clap::{Args, Parser, Subcommand};
use regex::Regex;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(
    name = "bulkren",
    version,
    about = "Safe batch file renamer: preview first, apply with --apply, undo any run",
    args_conflicts_with_subcommands = true,
    after_help = "Placeholders: {name} {ext} {.ext} {filename} {parent} {n} {n:03} {date} {date:%Y%m%d} \
{mtime:%Y-%m-%d} {exif_date} {exif_date:%Y-%m-%d_%H%M%S} {width} {height} {size}\n\
Examples:\n  bulkren -T '{exif_date}_{n:03}{.ext}' photos/\n  bulkren --find '(\\d+)-(\\w+)' --replace '$2-$1' *.txt\n  bulkren edit -r docs/\n  bulkren undo"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,
    #[command(flatten)]
    rename: RenameArgs,
}

#[derive(Args, Clone)]
struct SelectArgs {
    /// Files, folders (their contents) or glob patterns
    paths: Vec<PathBuf>,
    /// Descend into sub-folders
    #[arg(short, long)]
    recursive: bool,
    /// Only names matching this glob (repeatable), e.g. -g '*.jpg'
    #[arg(short, long)]
    glob: Vec<String>,
    /// Rename folders as well as files
    #[arg(long)]
    include_dirs: bool,
    /// Rename folders only
    #[arg(long)]
    dirs_only: bool,
    /// Include hidden files (names starting with a dot)
    #[arg(long)]
    hidden: bool,
    /// Order used for {n}
    #[arg(long, value_enum, default_value = "name")]
    sort: SortBy,
}

#[derive(Args, Clone)]
struct ApplyArgs {
    /// Rename without asking (otherwise: preview, then a y/N prompt on a terminal)
    #[arg(short = 'y', long, alias = "yes")]
    apply: bool,
    /// Only show the preview, never ask
    #[arg(short = 'n', long)]
    dry_run: bool,
}

#[derive(Args, Clone)]
struct RenameArgs {
    #[command(flatten)]
    select: SelectArgs,
    /// New name from a template, e.g. '{date}_{name}{.ext}'
    #[arg(short = 'T', long)]
    template: Option<String>,
    /// Regex to find in the name (stem only unless --whole)
    #[arg(short = 'f', long)]
    find: Option<String>,
    /// Replacement: $1 / ${group} captures plus {placeholders}
    #[arg(short = 'p', long)]
    replace: Option<String>,
    /// Apply --find to the whole file name including the extension
    #[arg(long)]
    whole: bool,
    /// Change the case of the name (not the extension)
    #[arg(short, long, value_enum)]
    case: Option<Case>,
    /// Lower-case the extension (.JPG -> .jpg)
    #[arg(long)]
    lower_ext: bool,
    /// Replace runs of spaces with this text (e.g. "_")
    #[arg(long, value_name = "TEXT")]
    spaces: Option<String>,
    /// Remove spaces entirely
    #[arg(long, conflicts_with = "spaces")]
    strip_spaces: bool,
    /// Transliterate to plain ASCII (Crème Brûlée -> Creme Brulee)
    #[arg(long)]
    ascii: bool,
    /// First value of {n}
    #[arg(long, default_value_t = 1, allow_negative_numbers = true)]
    start: i64,
    /// Step of {n}
    #[arg(long, default_value_t = 1, allow_negative_numbers = true)]
    step: i64,
    /// Use the modification time when a file has no EXIF date
    #[arg(long)]
    exif_fallback_mtime: bool,
    /// Leave out files whose new name can't be computed instead of stopping
    #[arg(long)]
    skip_errors: bool,
    #[command(flatten)]
    apply: ApplyArgs,
}

#[derive(Subcommand)]
enum Cmd {
    /// Rename by editing the list of names in $EDITOR
    Edit {
        #[command(flatten)]
        select: SelectArgs,
        /// Editor command (default: $VISUAL, $EDITOR; none = print the file path and wait)
        #[arg(long)]
        editor: Option<String>,
        /// Read the edited list from this file instead of opening an editor
        #[arg(long)]
        from_file: Option<PathBuf>,
        #[command(flatten)]
        apply: ApplyArgs,
    },
    /// Revert the last applied run
    Undo {
        /// Show the journal of recent runs
        #[arg(long)]
        list: bool,
        #[command(flatten)]
        apply: ApplyArgs,
    },
}

fn selection(s: &SelectArgs) -> Selection {
    Selection {
        recursive: s.recursive,
        globs: s.glob.clone(),
        include_dirs: s.include_dirs,
        dirs_only: s.dirs_only,
        hidden: s.hidden,
        sort: s.sort,
    }
}

fn shown(p: &Path) -> String {
    let cwd = std::env::current_dir().unwrap_or_default();
    edit::display_path(p, &cwd)
}

fn preview(ops: &[Op]) {
    let olds: Vec<String> = ops.iter().map(|o| shown(&o.from)).collect();
    let w = olds
        .iter()
        .map(|s| s.chars().count())
        .max()
        .unwrap_or(0)
        .min(60);
    for (o, old) in ops.iter().zip(&olds) {
        let new =
            o.to.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
        let pad = w.saturating_sub(old.chars().count());
        println!("  {old}{}  ->  {new}", " ".repeat(pad));
    }
}

/// Show the plan and apply it if asked / confirmed.
/// Returns (exit code, whether the renames were carried out).
fn review_and_apply(
    ops: Vec<Op>,
    unchanged: usize,
    a: &ApplyArgs,
    journal: Option<&JournalStore>,
    what: &str,
) -> Result<(i32, bool)> {
    if ops.is_empty() {
        eprintln!("nothing to {what} ({unchanged} file(s) already have the requested name)");
        return Ok((0, false));
    }
    preview(&ops);
    let problems = plan::validate(&ops);
    for (i, msg) in &problems {
        eprintln!("  ! {}: {msg}", shown(&ops[*i].from));
    }
    let mut summary = format!("{} to {what}", ops.len());
    if unchanged > 0 {
        summary.push_str(&format!(", {unchanged} unchanged"));
    }
    if !problems.is_empty() {
        eprintln!(
            "{summary}; {} conflict(s) — nothing was renamed",
            problems.len()
        );
        return Ok((1, false));
    }
    let go = if a.dry_run {
        false
    } else if a.apply {
        true
    } else if std::io::stdin().is_terminal() {
        eprint!("{summary}. Apply? [y/N] ");
        std::io::stderr().flush()?;
        let mut s = String::new();
        std::io::stdin().read_line(&mut s)?;
        matches!(s.trim(), "y" | "Y" | "yes" | "Yes")
    } else {
        false
    };
    if !go {
        eprintln!("{summary}; preview only — re-run with --apply (-y) to {what}");
        return Ok((0, false));
    }
    let jp = plan::execute(&ops, journal)?;
    match jp {
        Some(_) => eprintln!("renamed {} file(s). Undo with: bulkren undo", ops.len()),
        None => eprintln!("done: {} file(s)", ops.len()),
    }
    Ok((0, true))
}

fn run_rename(r: RenameArgs) -> Result<i32> {
    if r.select.paths.is_empty() {
        bail!("no files given (try: bulkren --help)");
    }
    let t = Transform {
        template: r.template.as_deref().map(Template::parse).transpose()?,
        find: r.find.as_deref().map(Regex::new).transpose()?,
        replace: r.replace.as_deref().map(Template::parse).transpose()?,
        whole: r.whole,
        case: r.case,
        lower_ext: r.lower_ext,
        spaces: if r.strip_spaces {
            Some(String::new())
        } else {
            r.spaces.clone()
        },
        ascii: r.ascii,
        start: r.start,
        step: r.step,
        exif_fallback_mtime: r.exif_fallback_mtime,
    };
    t.validate()?;
    if t.template.is_none()
        && t.find.is_none()
        && t.case.is_none()
        && !t.lower_ext
        && t.spaces.is_none()
        && !t.ascii
    {
        bail!("say how to rename: --template, --find/--replace, --case, --spaces, --ascii or --lower-ext (or use `bulkren edit`)");
    }
    let files = selection(&r.select).collect(&r.select.paths)?;
    if files.is_empty() {
        bail!("no files matched");
    }
    let now = chrono::Local::now();
    let mut ops = Vec::new();
    let mut unchanged = 0;
    let mut errors = 0;
    for (i, f) in files.iter().enumerate() {
        match t.new_name(f, i, now) {
            Ok(n) => {
                let to = f.with_file_name(&n);
                if to == *f {
                    unchanged += 1;
                } else {
                    ops.push(Op {
                        from: f.clone(),
                        to,
                    });
                }
            }
            Err(e) => {
                errors += 1;
                eprintln!("  ! {}: {e:#}", shown(f));
            }
        }
    }
    if errors > 0 && !r.skip_errors {
        bail!("{errors} file(s) can't be named; fix that or pass --skip-errors (or --exif-fallback-mtime)");
    }
    Ok(review_and_apply(
        ops,
        unchanged,
        &r.apply,
        Some(&JournalStore::default_location()),
        "rename",
    )?
    .0)
}

fn run_edit(
    select: SelectArgs,
    editor: Option<String>,
    from_file: Option<PathBuf>,
    a: ApplyArgs,
) -> Result<i32> {
    let mut select = select;
    if select.paths.is_empty() {
        select.paths.push(PathBuf::from("."));
    }
    let files = selection(&select).collect(&select.paths)?;
    if files.is_empty() {
        bail!("no files selected");
    }
    let cwd = std::env::current_dir()?;
    let lines: Vec<String> = files.iter().map(|p| edit::display_path(p, &cwd)).collect();
    let edited = match from_file {
        Some(p) => std::fs::read_to_string(p)?,
        None => {
            let tmp = edit::write_list(&lines)?;
            let res = edit::run_editor(&tmp, editor);
            let text = std::fs::read_to_string(&tmp);
            let _ = std::fs::remove_file(&tmp);
            res?;
            text?
        }
    };
    let names = edit::parse_edited(&lines, &edited)?;
    let mut ops = Vec::new();
    for (f, n) in files.iter().zip(names) {
        if let Some(n) = n {
            ops.push(Op {
                from: f.clone(),
                to: f.with_file_name(n),
            });
        }
    }
    let unchanged = files.len() - ops.len();
    Ok(review_and_apply(
        ops,
        unchanged,
        &a,
        Some(&JournalStore::default_location()),
        "rename",
    )?
    .0)
}

fn run_undo(list: bool, a: ApplyArgs) -> Result<i32> {
    let store = JournalStore::default_location();
    if list {
        for (p, j) in store.list()?.iter().take(20) {
            println!(
                "{}  {:<11}  {} file(s)  in {}",
                p.file_stem().unwrap_or_default().to_string_lossy(),
                j.status,
                j.ops.len(),
                j.cwd.display()
            );
        }
        return Ok(0);
    }
    let (path, ops, notes) = plan::undo_last(&store, false)?;
    for n in &notes {
        eprintln!("  ! {n}");
    }
    eprintln!(
        "undoing run {}",
        path.file_stem().unwrap_or_default().to_string_lossy()
    );
    let (code, applied) = review_and_apply(ops, 0, &a, None, "restore")?;
    if applied {
        plan::mark_undone(&store, &path)?;
    }
    Ok(code)
}

fn main() {
    let cli = Cli::parse();
    let res = match cli.cmd {
        Some(Cmd::Edit {
            select,
            editor,
            from_file,
            apply,
        }) => run_edit(select, editor, from_file, apply),
        Some(Cmd::Undo { list, apply }) => run_undo(list, apply),
        None => run_rename(cli.rename),
    };
    match res {
        Ok(c) => std::process::exit(c),
        Err(e) => {
            eprintln!("bulkren: error: {e:#}");
            std::process::exit(2);
        }
    }
}
