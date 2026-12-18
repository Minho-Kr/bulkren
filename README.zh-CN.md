[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# bulkren — 安全地批量重命名数百个文件：先预览，随时撤销

bulkren 是一个不会给你"惊喜"的终端批量重命名工具。每次运行都会先显示预览表，只有加上 `--apply`（或在提示时输入 `y`）才会真正重命名。它从不覆盖文件，能正确处理互换和循环重命名，并把每次运行记录到日志中，可以用 `bulkren undo` 恢复原样。它还能按照片的拍摄日期命名。

## 杀手级功能

1. **通过编辑文本来重命名** — `bulkren edit photos/` 会在 `$EDITOR`（Vim、nano、`code --wait` 等）中打开文件名列表。修改各行、保存并关闭后，bulkren 会逐行把文件改成你输入的名字。如果没有设置编辑器，它会打印临时文件路径，方便你用任何图形界面编辑器，然后等待你按回车。脚本中可用 `--from-file` 传入事先准备好的列表。
2. **撤销日志 + 防冲突执行** — 每次实际执行都会写入日志；`bulkren undo` 撤销最近一次运行（再运行一次可以继续往前撤销，`bulkren undo --list` 显示历史）。在移动任何文件之前都会检查计划：两个文件得到相同的名字（即使只是大小写不同）或目标已存在时，运行会停止。互换和循环（`a→b`、`b→a`）通过临时名称完成，中途失败会回滚已完成的部分。
3. **识别照片/媒体的模板** — `{exif_date}` 从 JPEG 的 EXIF 读取拍摄时间（可用任意 strftime 格式，如 `{exif_date:%Y-%m-%d_%H%M%S}`），`{width}x{height}` 从文件头读取图片尺寸（JPEG、PNG、GIF、WebP、HEIF 等），`{mtime:%Y-%m-%d}` 使用修改时间。没有 EXIF 的照片可以用 `--exif-fallback-mtime`。

## 功能

- 按路径、文件夹（其中的内容）、通配符模式（bulkren 自己展开，在 Windows 上也好用）、`-r` 递归、`-g '*.jpg'` 名称过滤、`--hidden`、`--include-dirs` / `--dirs-only` 选择文件。
- 带捕获组的正则查找/替换：`--find '(\d+)-(\w+)' --replace '$2-$1'`（默认只作用于不含扩展名的部分，`--whole` 作用于完整文件名）。
- 模板：`{name}` `{ext}` `{.ext}` `{filename}` `{parent}` `{n}` `{n:03}`（`--start`、`--step`）`{date}` `{date:%Y%m%d}` `{mtime}` `{exif_date}` `{width}` `{height}` `{size}`。占位符在 `--replace` 中同样可用。
- 大小写转换：`--case lower|upper|title|snake|kebab|camel`，`--lower-ext`。
- 空格：`--spaces _` 替换连续空格，`--strip-spaces` 删除空格。
- `--ascii` 音译为纯 ASCII（`Résumé` → `Resume`，`東京` → `Dong Jing`）；新名字中 Windows/macOS/Linux 不接受的字符会被清理，重命名也绝不会把文件移到别的文件夹。
- 计数器按自然顺序（`img2` 在 `img10` 之前），也可用 `--sort mtime`。
- 成功或仅预览时退出码为 0，因冲突停止时为 1，出错时为 2。

## 安装

```sh
cargo build --release
# binary: target/release/bulkren  (bulkren.exe on Windows)
```

日志保存在 `~/.local/state/bulkren/journal`（Linux）、`~/Library/Application Support/bulkren/journal`（macOS）或 `%LOCALAPPDATA%\bulkren\journal`（Windows）；设置 `BULKREN_JOURNAL_DIR` 可以更改位置。

## 用法

按拍摄日期和尺寸给照片命名（先预览，再执行）：

```console
$ bulkren -T '{exif_date:%Y-%m-%d_%H%M%S}_{width}x{height}{.ext}' --lower-ext photos/
  photos/IMG_1001.JPG  ->  2024-08-03_091500_4032x3024.jpg
  photos/IMG_1002.JPG  ->  2024-08-03_184012_3024x4032.jpg
  photos/IMG_1003.JPG  ->  2024-08-04_070255_4032x3024.jpg
3 to rename; preview only — re-run with --apply (-y) to rename
$ bulkren -T '{exif_date:%Y-%m-%d_%H%M%S}_{width}x{height}{.ext}' --lower-ext photos/ --apply
renamed 3 file(s). Undo with: bulkren undo
```

整理文件名（kebab case、ASCII、小写扩展名）：

```console
$ bulkren docs/ --case kebab --ascii --lower-ext -y
  docs/Meeting Notes 1.txt   ->  meeting-notes-1.txt
  docs/Meeting Notes 2.txt   ->  meeting-notes-2.txt
  docs/Meeting Notes 10.txt  ->  meeting-notes-10.txt
  docs/Résumé Final.PDF      ->  resume-final.pdf
renamed 4 file(s). Undo with: bulkren undo
```

带捕获组的正则加计数器：

```console
$ bulkren docs/ -f '^meeting-notes-(\d+)$' -p 'notes_{n:02}_was$1' -y
  docs/meeting-notes-1.txt   ->  notes_01_was1.txt
  docs/meeting-notes-2.txt   ->  notes_02_was2.txt
  docs/meeting-notes-10.txt  ->  notes_03_was10.txt
renamed 3 file(s). Undo with: bulkren undo
```

逐次撤销：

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

通过编辑重命名（这里在编辑器中互换了两行——安全的互换）：

```console
$ bulkren edit docs/
  docs/Meeting Notes 1.txt  ->  Meeting Notes 2.txt
  docs/Meeting Notes 2.txt  ->  Meeting Notes 1.txt
2 to rename. Apply? [y/N] y
renamed 2 file(s). Undo with: bulkren undo
```

有冲突时，在改动任何文件之前就会停止：

```console
$ bulkren docs -g 'Meeting Notes 1.txt' -T 'existing.txt' -y
  docs/Meeting Notes 1.txt  ->  existing.txt
  ! docs/Meeting Notes 1.txt: docs/existing.txt already exists (never overwritten)
1 to rename; 1 conflict(s) — nothing was renamed
```

## 许可证

可任选 [Apache License 2.0](LICENSE-APACHE) 或 [MIT License](LICENSE-MIT) 使用。
