[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# bulkren — 何百ものファイル名を安全に変更：まずプレビュー、いつでも元に戻せる

bulkren は、驚かせることのないターミナル用の一括リネームツールです。毎回まずプレビュー表を表示し、`--apply` を付けるかプロンプトで `y` を入力したときだけ名前を変更します。ファイルを上書きすることはなく、入れ替えや循環も正しく処理し、すべての実行をジャーナルに記録するので `bulkren undo` で元に戻せます。写真は撮影日で名前を付けることもできます。

## キラー機能

1. **テキストを編集してリネーム** — `bulkren edit photos/` は名前の一覧を `$EDITOR`（Vim、nano、`code --wait` など）で開きます。行を書き換えて保存して閉じると、入力したとおりに 1 行ずつファイル名を変更します。エディタが設定されていなければ一時ファイルのパスを表示するので任意の GUI エディタを使え、Enter が押されるまで待ちます。スクリプト用には `--from-file` で用意した一覧を渡せます。
2. **元に戻すジャーナル + 衝突に安全な実行** — 適用した実行ごとにジャーナルを書き、`bulkren undo` で直前の実行を元に戻します（もう一度実行するとさらに前へ。`bulkren undo --list` で履歴を表示）。何かを動かす前に計画を検査し、2 つのファイルが同じ名前になる（大文字小文字だけの違いも含む）場合や、変更先がすでに存在する場合は実行を止めます。入れ替えや循環（`a→b`、`b→a`）は一時名を経由して処理し、途中で失敗したら行った変更を巻き戻します。
3. **写真/メディア対応テンプレート** — `{exif_date}` は JPEG の EXIF から撮影日時を読み取り（`{exif_date:%Y-%m-%d_%H%M%S}` のように任意の strftime 形式）、`{width}x{height}` はファイルヘッダーから画像サイズを読み取り（JPEG、PNG、GIF、WebP、HEIF など）、`{mtime:%Y-%m-%d}` は更新日時を使います。EXIF のない写真には `--exif-fallback-mtime` を使えます。

## 機能

- パス、フォルダ（中身）、glob パターン（bulkren 自身が展開するので Windows でも便利）、`-r` 再帰、`-g '*.jpg'` 名前フィルタ、`--hidden`、`--include-dirs` / `--dirs-only` でファイルを選択。
- キャプチャグループ付きの正規表現置換：`--find '(\d+)-(\w+)' --replace '$2-$1'`（既定は拡張子を除いた名前、`--whole` で名前全体）。
- テンプレート：`{name}` `{ext}` `{.ext}` `{filename}` `{parent}` `{n}` `{n:03}`（`--start`、`--step`）`{date}` `{date:%Y%m%d}` `{mtime}` `{exif_date}` `{width}` `{height}` `{size}`。`--replace` の中でも使えます。
- 大文字小文字の変換：`--case lower|upper|title|snake|kebab|camel`、`--lower-ext`。
- 空白：`--spaces _` は連続する空白を置き換え、`--strip-spaces` は削除します。
- `--ascii` はプレーンな ASCII に音訳します（`Résumé` → `Resume`、`東京` → `Dong Jing`）。新しい名前からは Windows/macOS/Linux が受け付けない文字を取り除き、リネームでファイルが別のフォルダへ移動することはありません。
- カウンターは自然順（`img2` が `img10` より先）、または `--sort mtime`。
- 成功またはプレビューのみなら終了コード 0、衝突で止まったら 1、エラーなら 2。

## インストール

```sh
cargo build --release
# binary: target/release/bulkren  (bulkren.exe on Windows)
```

ジャーナルは `~/.local/state/bulkren/journal`（Linux）、`~/Library/Application Support/bulkren/journal`（macOS）、`%LOCALAPPDATA%\bulkren\journal`（Windows）に保存されます。場所を変えるには `BULKREN_JOURNAL_DIR` を設定してください。

## 使い方

撮影日とサイズで写真に名前を付ける（プレビューしてから適用）：

```console
$ bulkren -T '{exif_date:%Y-%m-%d_%H%M%S}_{width}x{height}{.ext}' --lower-ext photos/
  photos/IMG_1001.JPG  ->  2024-08-03_091500_4032x3024.jpg
  photos/IMG_1002.JPG  ->  2024-08-03_184012_3024x4032.jpg
  photos/IMG_1003.JPG  ->  2024-08-04_070255_4032x3024.jpg
3 to rename; preview only — re-run with --apply (-y) to rename
$ bulkren -T '{exif_date:%Y-%m-%d_%H%M%S}_{width}x{height}{.ext}' --lower-ext photos/ --apply
renamed 3 file(s). Undo with: bulkren undo
```

名前を整える（kebab case、ASCII、小文字の拡張子）：

```console
$ bulkren docs/ --case kebab --ascii --lower-ext -y
  docs/Meeting Notes 1.txt   ->  meeting-notes-1.txt
  docs/Meeting Notes 2.txt   ->  meeting-notes-2.txt
  docs/Meeting Notes 10.txt  ->  meeting-notes-10.txt
  docs/Résumé Final.PDF      ->  resume-final.pdf
renamed 4 file(s). Undo with: bulkren undo
```

キャプチャグループ付き正規表現とカウンター：

```console
$ bulkren docs/ -f '^meeting-notes-(\d+)$' -p 'notes_{n:02}_was$1' -y
  docs/meeting-notes-1.txt   ->  notes_01_was1.txt
  docs/meeting-notes-2.txt   ->  notes_02_was2.txt
  docs/meeting-notes-10.txt  ->  notes_03_was10.txt
renamed 3 file(s). Undo with: bulkren undo
```

1 回ずつ元に戻す：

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

テキスト編集でリネーム（ここではエディタで 2 行を入れ替えました。安全な入れ替えです）：

```console
$ bulkren edit docs/
  docs/Meeting Notes 1.txt  ->  Meeting Notes 2.txt
  docs/Meeting Notes 2.txt  ->  Meeting Notes 1.txt
2 to rename. Apply? [y/N] y
renamed 2 file(s). Undo with: bulkren undo
```

衝突があれば、何も変更する前に止まります：

```console
$ bulkren docs -g 'Meeting Notes 1.txt' -T 'existing.txt' -y
  docs/Meeting Notes 1.txt  ->  existing.txt
  ! docs/Meeting Notes 1.txt: docs/existing.txt already exists (never overwritten)
1 to rename; 1 conflict(s) — nothing was renamed
```

## ライセンス

[Apache License 2.0](LICENSE-APACHE) または [MIT License](LICENSE-MIT) のいずれかを選んで利用できます。
