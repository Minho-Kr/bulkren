use crate::edit::parse_edited;
use crate::media;
use crate::plan::{self, JournalStore, Op};
use crate::select::{natural_cmp, Selection};
use crate::template::{split_name, Ctx, Template};
use crate::transform::{apply_case, sanitize, Case, Transform};
use chrono::{Local, TimeZone};
use regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};

fn touch(p: &Path, content: &str) {
    if let Some(d) = p.parent() {
        fs::create_dir_all(d).unwrap();
    }
    fs::write(p, content).unwrap();
}

fn now() -> chrono::DateTime<Local> {
    Local.with_ymd_and_hms(2026, 3, 9, 12, 0, 0).unwrap()
}

fn ctx(p: &Path, n: i64) -> Ctx<'_> {
    Ctx {
        path: p,
        counter: n,
        now: now(),
        media: None,
    }
}

/// A tiny but well-formed JPEG header: EXIF APP1 with DateTimeOriginal and a SOF0 with the size.
fn make_jpeg(w: u16, h: u16, date: &str) -> Vec<u8> {
    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"II*\0");
    tiff.extend_from_slice(&8u32.to_le_bytes());
    // IFD0: one entry, ExifIFDPointer -> 26
    tiff.extend_from_slice(&1u16.to_le_bytes());
    tiff.extend_from_slice(&0x8769u16.to_le_bytes());
    tiff.extend_from_slice(&4u16.to_le_bytes());
    tiff.extend_from_slice(&1u32.to_le_bytes());
    tiff.extend_from_slice(&26u32.to_le_bytes());
    tiff.extend_from_slice(&0u32.to_le_bytes());
    // Exif IFD: DateTimeOriginal (ASCII, 20 bytes at offset 44)
    tiff.extend_from_slice(&1u16.to_le_bytes());
    tiff.extend_from_slice(&0x9003u16.to_le_bytes());
    tiff.extend_from_slice(&2u16.to_le_bytes());
    tiff.extend_from_slice(&20u32.to_le_bytes());
    tiff.extend_from_slice(&44u32.to_le_bytes());
    tiff.extend_from_slice(&0u32.to_le_bytes());
    assert_eq!(tiff.len(), 44);
    tiff.extend_from_slice(date.as_bytes());
    tiff.push(0);
    let mut j = vec![0xFF, 0xD8, 0xFF, 0xE1];
    j.extend_from_slice(&((2 + 6 + tiff.len()) as u16).to_be_bytes());
    j.extend_from_slice(b"Exif\0\0");
    j.extend_from_slice(&tiff);
    j.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x11, 0x08]);
    j.extend_from_slice(&h.to_be_bytes());
    j.extend_from_slice(&w.to_be_bytes());
    j.extend_from_slice(&[0x03, 0x01, 0x22, 0x00, 0x02, 0x11, 0x01, 0x03, 0x11, 0x01]);
    j.extend_from_slice(&[0xFF, 0xD9]);
    j
}

#[test]
fn template_parse_and_render() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("Holiday Pic.JPG");
    touch(&p, "x");
    let t = Template::parse("{date}_{name}-{n:03}{.ext} {{x}}").unwrap();
    assert_eq!(
        t.render(&ctx(&p, 7), false).unwrap(),
        "2026-03-09_Holiday Pic-007.JPG {x}"
    );
    let t = Template::parse("{date:%Y%m%d}.{ext}|{filename}").unwrap();
    assert_eq!(
        t.render(&ctx(&p, 1), false).unwrap(),
        "20260309.JPG|Holiday Pic.JPG"
    );
    assert!(Template::parse("{nope}").is_err());
    assert!(Template::parse("{name").is_err());
    assert!(Template::parse("{date:%Q}").is_err());
    assert!(Template::parse("{name:03}").is_err());
    assert_eq!(split_name(".bashrc"), (".bashrc", ""));
    assert_eq!(split_name("a.tar.gz"), ("a.tar", "gz"));
    // parent folder name
    let t = Template::parse("{parent}_{n}").unwrap();
    let parent = d
        .path()
        .canonicalize()
        .unwrap()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert_eq!(t.render(&ctx(&p, 2), false).unwrap(), format!("{parent}_2"));
}

#[test]
fn case_conversions_and_sanitize() {
    assert_eq!(
        apply_case("myHolidayPhoto 2024", Case::Snake),
        "my_holiday_photo_2024"
    );
    assert_eq!(apply_case("My File_name", Case::Kebab), "my-file-name");
    assert_eq!(
        apply_case("hello wORLD-again", Case::Title),
        "Hello World-Again"
    );
    assert_eq!(apply_case("some_file name", Case::Camel), "someFileName");
    assert_eq!(apply_case("Mixed", Case::Upper), "MIXED");
    assert_eq!(sanitize("a/b:c?.txt. "), "a_b_c_.txt");
    assert_eq!(
        crate::transform::to_ascii("東京 Café.txt"),
        "Dong Jing Cafe.txt"
    );
}

#[test]
fn natural_sort_orders_numbers() {
    let mut v = vec!["img10.jpg", "img2.jpg", "Img1.jpg", "img02.jpg"];
    v.sort_by(|a, b| natural_cmp(a, b));
    assert_eq!(v, vec!["Img1.jpg", "img2.jpg", "img02.jpg", "img10.jpg"]);
}

#[test]
fn transform_regex_captures_spaces_ascii() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("2024-05-01 Crème Brûlée.TXT");
    touch(&p, "x");
    let t = Transform {
        find: Some(Regex::new(r"^(\d{4})-(\d{2})-(\d{2}) (.*)$").unwrap()),
        replace: Some(Template::parse("${4} $3.$2.$1 #{n:02}").unwrap()),
        spaces: Some("_".into()),
        ascii: true,
        lower_ext: true,
        start: 5,
        step: 1,
        ..Default::default()
    };
    assert_eq!(
        t.new_name(&p, 0, now()).unwrap(),
        "Creme_Brulee_01.05.2024_#05.txt"
    );
    let t = Transform {
        case: Some(Case::Kebab),
        ..Default::default()
    };
    assert_eq!(
        t.new_name(&p, 0, now()).unwrap(),
        "2024-05-01-crème-brûlée.TXT"
    );
    let t = Transform {
        find: Some(Regex::new("x").unwrap()),
        ..Default::default()
    };
    assert!(t.validate().is_err());
}

#[test]
fn selection_recursive_glob_hidden() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    touch(&r.join("a.jpg"), "");
    touch(&r.join("b.png"), "");
    touch(&r.join(".hidden.jpg"), "");
    touch(&r.join("sub/c.jpg"), "");
    let names = |v: Vec<PathBuf>| {
        v.iter()
            .map(|p| p.strip_prefix(r).unwrap().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
    };
    let s = Selection {
        globs: vec!["*.jpg".into()],
        ..Default::default()
    };
    assert_eq!(names(s.collect(&[r.to_path_buf()]).unwrap()), vec!["a.jpg"]);
    let s = Selection {
        recursive: true,
        globs: vec!["*.jpg".into()],
        hidden: true,
        ..Default::default()
    };
    assert_eq!(
        names(s.collect(&[r.to_path_buf()]).unwrap()),
        vec![".hidden.jpg", "a.jpg", "sub/c.jpg"]
    );
    let s = Selection {
        recursive: true,
        include_dirs: true,
        ..Default::default()
    };
    assert!(
        s.collect(&[r.to_path_buf()]).is_err(),
        "folder and its contents in one run"
    );
    let s = Selection::default();
    let pat = r.join("*.png");
    assert_eq!(names(s.collect(&[pat]).unwrap()), vec!["b.png"]);
}

#[test]
fn validate_detects_collisions_and_never_overwrites() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    for n in ["a", "b", "keep"] {
        touch(&r.join(n), n);
    }
    let dup = vec![
        Op {
            from: r.join("a"),
            to: r.join("x"),
        },
        Op {
            from: r.join("b"),
            to: r.join("X"),
        },
    ];
    assert_eq!(
        plan::validate(&dup).len(),
        1,
        "case-insensitive duplicate target"
    );
    let clobber = vec![Op {
        from: r.join("a"),
        to: r.join("keep"),
    }];
    assert!(plan::validate(&clobber)[0].1.contains("never overwritten"));
    assert!(plan::execute(&clobber, None).is_err());
    assert_eq!(fs::read_to_string(r.join("keep")).unwrap(), "keep");
    // target is another source that moves away: fine
    let chain = vec![
        Op {
            from: r.join("a"),
            to: r.join("b"),
        },
        Op {
            from: r.join("b"),
            to: r.join("c"),
        },
    ];
    assert!(plan::validate(&chain).is_empty());
}

#[test]
fn swaps_cycles_and_undo() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    let store = JournalStore {
        dir: r.join("journal"),
    };
    for n in ["a", "b", "c"] {
        touch(&r.join("f").join(n), n);
    }
    let f = r.join("f");
    // 3-cycle a->b->c->a
    let ops = vec![
        Op {
            from: f.join("a"),
            to: f.join("b"),
        },
        Op {
            from: f.join("b"),
            to: f.join("c"),
        },
        Op {
            from: f.join("c"),
            to: f.join("a"),
        },
    ];
    let jp = plan::execute(&ops, Some(&store)).unwrap().unwrap();
    assert_eq!(fs::read_to_string(f.join("b")).unwrap(), "a");
    assert_eq!(fs::read_to_string(f.join("c")).unwrap(), "b");
    assert_eq!(fs::read_to_string(f.join("a")).unwrap(), "c");
    assert_eq!(fs::read_dir(&f).unwrap().count(), 3, "no temp files left");
    let j: plan::Journal = serde_json::from_str(&fs::read_to_string(&jp).unwrap()).unwrap();
    assert_eq!(j.status, "applied");
    // swap a<->b as a second run
    let swap = vec![
        Op {
            from: f.join("a"),
            to: f.join("b"),
        },
        Op {
            from: f.join("b"),
            to: f.join("a"),
        },
    ];
    std::thread::sleep(std::time::Duration::from_millis(5));
    plan::execute(&swap, Some(&store)).unwrap();
    assert_eq!(fs::read_to_string(f.join("a")).unwrap(), "a");
    // undo twice -> back to the start
    plan::undo_last(&store, true).unwrap();
    assert_eq!(fs::read_to_string(f.join("a")).unwrap(), "c");
    plan::undo_last(&store, true).unwrap();
    for n in ["a", "b", "c"] {
        assert_eq!(fs::read_to_string(f.join(n)).unwrap(), n);
    }
    assert!(
        plan::undo_last(&store, true).is_err(),
        "nothing left to undo"
    );
}

#[test]
fn undo_recovers_interrupted_run() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    let store = JournalStore { dir: r.join("j") };
    touch(&r.join("tmpfile"), "data");
    let j = plan::Journal {
        version: 1,
        created: "x".into(),
        cwd: r.to_path_buf(),
        status: "in-progress".into(),
        ops: vec![plan::JournalOp {
            from: r.join("orig"),
            to: r.join("new"),
            tmp: r.join("tmpfile"),
        }],
    };
    fs::create_dir_all(&store.dir).unwrap();
    fs::write(
        store.dir.join("20260101T000000.json"),
        serde_json::to_string(&j).unwrap(),
    )
    .unwrap();
    plan::undo_last(&store, true).unwrap();
    assert_eq!(fs::read_to_string(r.join("orig")).unwrap(), "data");
}

#[test]
fn edit_list_parsing() {
    let orig = vec!["docs/a.txt".to_string(), "docs/b.txt".into(), "c.md".into()];
    let got = parse_edited(&orig, "docs/a.txt\ndocs/beta.txt\nC.md\n\n").unwrap();
    assert_eq!(
        got,
        vec![None, Some("beta.txt".into()), Some("C.md".into())]
    );
    assert!(
        parse_edited(&orig, "docs/a.txt\nc.md\n").is_err(),
        "line removed"
    );
    assert!(
        parse_edited(&orig, "docs/a.txt\nother/b.txt\nc.md").is_err(),
        "moved"
    );
    assert!(
        parse_edited(&orig, "docs/a.txt\ndocs/\nc.md").is_err(),
        "empty name"
    );
}

#[test]
fn exif_and_image_size_templates() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("IMG_0001.JPG");
    fs::write(&p, make_jpeg(640, 480, "2023:07:14 10:22:33")).unwrap();
    let info = media::load(&p, true, true);
    assert_eq!(info.dims, Some((640, 480)));
    assert_eq!(info.exif_date.unwrap().to_string(), "2023-07-14 10:22:33");
    let t = Transform {
        template: Some(
            Template::parse("{exif_date:%Y-%m-%d_%H%M%S}_{width}x{height}{.ext}").unwrap(),
        ),
        lower_ext: true,
        ..Default::default()
    };
    assert_eq!(
        t.new_name(&p, 0, now()).unwrap(),
        "2023-07-14_102233_640x480.jpg"
    );
    // no EXIF: error, or mtime fallback when asked
    let q = d.path().join("plain.jpg");
    fs::write(&q, b"not really a jpeg").unwrap();
    let mt = Local.with_ymd_and_hms(2021, 1, 2, 3, 4, 5).unwrap();
    fs::File::options()
        .write(true)
        .open(&q)
        .unwrap()
        .set_modified(mt.into())
        .unwrap();
    let t = Transform {
        template: Some(Template::parse("{exif_date:%Y%m%d}{.ext}").unwrap()),
        ..Default::default()
    };
    assert!(t.new_name(&q, 0, now()).is_err());
    let t = Transform {
        exif_fallback_mtime: true,
        ..t
    };
    assert_eq!(t.new_name(&q, 0, now()).unwrap(), "20210102.jpg");
    let t = Transform {
        template: Some(Template::parse("{mtime:%Y-%m-%d}_{name}{.ext}").unwrap()),
        ..Default::default()
    };
    assert_eq!(t.new_name(&q, 0, now()).unwrap(), "2021-01-02_plain.jpg");
}
