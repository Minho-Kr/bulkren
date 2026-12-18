[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# bulkren — rename hundreds of files safely: preview first, undo anytime

bulkren is a batch file renamer for the terminal that never surprises you. Every run shows a preview table first and only renames after `--apply` (or a `y` at the prompt). It never overwrites a file, handles swaps and cycles correctly, records every run in a journal so `bulkren undo` can put things back, and can name photos by the date they were taken.

## Killer features

1. **Rename by editing text** — `bulkren edit photos/` opens the list of names in `$EDITOR` (Vim, nano, `code --wait`…). Change the lines, save, close: bulkren renames each file to what you typed, line by line. With no editor set it prints the temp file path so you can use any GUI editor, then waits for Enter. `--from-file` takes a prepared list for scripts.
2. **Undo journal + collision-safe execution** — every applied run writes a journal; `bulkren undo` reverts the last run (run it again to go further back, `bulkren undo --list` shows the history). Plans are checked before anything moves: two files getting the same name (even differing only by case) or a target that already exists stops the run. Swaps and cycles (`a→b`, `b→a`) go through temporary names, and a failure halfway rolls back what was done.
3. **Photo/media-aware templates** — `{exif_date}` reads the capture date from JPEG EXIF (with any strftime format, e.g. `{exif_date:%Y-%m-%d_%H%M%S}`), `{width}x{height}` reads the image size from the file header (JPEG, PNG, GIF, WebP, HEIF and more), and `{mtime:%Y-%m-%d}` uses the modification time. `--exif-fallback-mtime` covers photos without EXIF.

## Features

- Select files by path, folder (its contents), glob pattern (expanded by bulkren too, handy on Windows), `-r` recursive, `-g '*.jpg'` name filter, `--hidden`, `--include-dirs` / `--dirs-only`.
- Regex find/replace with capture groups: `--find '(\d+)-(\w+)' --replace '$2-$1'` (stem only, or the whole name with `--whole`).
- Templates: `{name}` `{ext}` `{.ext}` `{filename}` `{parent}` `{n}` `{n:03}` (`--start`, `--step`) `{date}` `{date:%Y%m%d}` `{mtime}` `{exif_date}` `{width}` `{height}` `{size}`. Placeholders also work inside `--replace`.
- Case changes: `--case lower|upper|title|snake|kebab|camel`, `--lower-ext`.
- Spaces: `--spaces _` replaces runs of spaces, `--strip-spaces` removes them.
- `--ascii` transliterates to plain ASCII (`Résumé` → `Resume`, `東京` → `Dong Jing`); every new name is cleaned of characters Windows/macOS/Linux reject, and a rename never moves a file to another folder.
- Natural sort for counters (`img2` before `img10`), or `--sort mtime`.
- Exit code 0 on success or preview, 1 when conflicts stop the run, 2 on errors.

## Install

```sh
cargo build --release
# binary: target/release/bulkren  (bulkren.exe on Windows)
```

The journal lives in `~/.local/state/bulkren/journal` (Linux), `~/Library/Application Support/bulkren/journal` (macOS) or `%LOCALAPPDATA%\bulkren\journal` (Windows); set `BULKREN_JOURNAL_DIR` to change it.

## Usage

Name photos by capture date and size (preview, then apply):

```console
$ bulkren -T '{exif_date:%Y-%m-%d_%H%M%S}_{width}x{height}{.ext}' --lower-ext photos/
  photos/IMG_1001.JPG  ->  2024-08-03_091500_4032x3024.jpg
  photos/IMG_1002.JPG  ->  2024-08-03_184012_3024x4032.jpg
  photos/IMG_1003.JPG  ->  2024-08-04_070255_4032x3024.jpg
3 to rename; preview only — re-run with --apply (-y) to rename
$ bulkren -T '{exif_date:%Y-%m-%d_%H%M%S}_{width}x{height}{.ext}' --lower-ext photos/ --apply
renamed 3 file(s). Undo with: bulkren undo
```

Clean up names (kebab case, ASCII, lower-case extension):

```console
$ bulkren docs/ --case kebab --ascii --lower-ext -y
  docs/Meeting Notes 1.txt   ->  meeting-notes-1.txt
  docs/Meeting Notes 2.txt   ->  meeting-notes-2.txt
  docs/Meeting Notes 10.txt  ->  meeting-notes-10.txt
  docs/Résumé Final.PDF      ->  resume-final.pdf
renamed 4 file(s). Undo with: bulkren undo
```

Regex with capture groups plus a counter:

```console
$ bulkren docs/ -f '^meeting-notes-(\d+)$' -p 'notes_{n:02}_was$1' -y
  docs/meeting-notes-1.txt   ->  notes_01_was1.txt
  docs/meeting-notes-2.txt   ->  notes_02_was2.txt
  docs/meeting-notes-10.txt  ->  notes_03_was10.txt
renamed 3 file(s). Undo with: bulkren undo
```

Undo, one run at a time:

```console
$ bulkren undo --list
20261217T183157.437068  applied      3 file(s)  in /tmp/brdemo
20261217T183157.431406  applied      4 file(s)  in /tmp/brdemo
$ bulkren undo -y
undoing run 20261217T183157.437068
  docs/notes_01_was1.txt   ->  meeting-notes-1.txt
  docs/notes_02_was2.txt   ->  meeting-notes-2.txt
  docs/notes_03_was10.txt  ->  meeting-notes-10.txt
done: 3 file(s)
```

Rename by editing (here the two lines were swapped in the editor — a safe swap):

```console
$ bulkren edit docs/
  docs/Meeting Notes 1.txt  ->  Meeting Notes 2.txt
  docs/Meeting Notes 2.txt  ->  Meeting Notes 1.txt
2 to rename. Apply? [y/N] y
renamed 2 file(s). Undo with: bulkren undo
```

Conflicts stop the run before anything changes:

```console
$ bulkren docs -g 'Meeting Notes 1.txt' -T 'existing.txt' -y
  docs/Meeting Notes 1.txt  ->  existing.txt
  ! docs/Meeting Notes 1.txt: docs/existing.txt already exists (never overwritten)
1 to rename; 1 conflict(s) — nothing was renamed
```

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option. Unless you explicitly state otherwise, any contribution you submit for inclusion in this project, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
