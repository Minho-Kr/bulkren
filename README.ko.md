[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# bulkren — 수백 개의 파일 이름을 안전하게 바꿔요: 먼저 미리 보고, 언제든 되돌려요

bulkren은 사용자를 놀라게 하지 않는 터미널용 일괄 이름 변경 도구예요. 실행할 때마다 먼저 미리보기 표를 보여주고, `--apply`를 붙이거나 프롬프트에서 `y`를 입력해야만 이름을 바꿔요. 파일을 절대 덮어쓰지 않고, 서로 맞바꾸기와 순환 변경도 올바르게 처리하며, 모든 실행을 저널에 기록해서 `bulkren undo`로 되돌릴 수 있어요. 사진은 촬영한 날짜로 이름을 붙일 수도 있어요.

## 핵심 기능

1. **텍스트를 고쳐서 이름 바꾸기** — `bulkren edit photos/`는 이름 목록을 `$EDITOR`(Vim, nano, `code --wait` 등)로 열어요. 줄을 고치고 저장한 뒤 닫으면, 입력한 대로 한 줄씩 파일 이름을 바꿔요. 에디터가 설정되어 있지 않으면 임시 파일 경로를 보여주므로 어떤 GUI 에디터든 쓸 수 있고, Enter를 누를 때까지 기다려요. 스크립트용으로 `--from-file`에 미리 만든 목록을 넘길 수도 있어요.
2. **되돌리기 저널 + 충돌에 안전한 실행** — 적용한 실행마다 저널을 남기고, `bulkren undo`로 마지막 실행을 되돌려요(다시 실행하면 그 이전으로 더 돌아가고, `bulkren undo --list`로 기록을 볼 수 있어요). 아무것도 옮기기 전에 계획을 검사해요. 두 파일이 같은 이름이 되거나(대소문자만 달라도 포함) 대상 이름이 이미 있으면 실행을 멈춰요. 맞바꾸기와 순환(`a→b`, `b→a`)은 임시 이름을 거쳐 처리하고, 중간에 실패하면 이미 바꾼 것을 되돌려요.
3. **사진/미디어를 이해하는 템플릿** — `{exif_date}`는 JPEG EXIF에서 촬영 날짜를 읽고(`{exif_date:%Y-%m-%d_%H%M%S}`처럼 strftime 형식을 자유롭게 써요), `{width}x{height}`는 파일 헤더에서 이미지 크기를 읽고(JPEG, PNG, GIF, WebP, HEIF 등), `{mtime:%Y-%m-%d}`는 수정 시각을 써요. EXIF가 없는 사진은 `--exif-fallback-mtime`으로 처리해요.

## 기능

- 경로, 폴더(그 안의 내용), glob 패턴(bulkren이 직접 펼쳐서 Windows에서도 편해요), `-r` 하위 폴더 포함, `-g '*.jpg'` 이름 필터, `--hidden`, `--include-dirs` / `--dirs-only`로 파일을 골라요.
- 캡처 그룹을 쓰는 정규식 찾기/바꾸기: `--find '(\d+)-(\w+)' --replace '$2-$1'`(기본은 확장자를 뺀 이름, `--whole`이면 전체 이름).
- 템플릿: `{name}` `{ext}` `{.ext}` `{filename}` `{parent}` `{n}` `{n:03}`(`--start`, `--step`) `{date}` `{date:%Y%m%d}` `{mtime}` `{exif_date}` `{width}` `{height}` `{size}`. `--replace` 안에서도 쓸 수 있어요.
- 대소문자 변경: `--case lower|upper|title|snake|kebab|camel`, `--lower-ext`.
- 공백: `--spaces _`는 연속된 공백을 바꾸고, `--strip-spaces`는 없애요.
- `--ascii`는 일반 ASCII로 음역해요(`Résumé` → `Resume`, `東京` → `Dong Jing`). 새 이름에서는 Windows/macOS/Linux가 거부하는 문자를 정리하고, 이름 변경으로 파일이 다른 폴더로 옮겨지는 일은 없어요.
- 카운터는 자연 정렬 순서(`img2`가 `img10`보다 먼저)를 따르고, `--sort mtime`도 쓸 수 있어요.
- 성공하거나 미리보기만 했으면 종료 코드 0, 충돌로 멈추면 1, 오류면 2예요.

## 설치

```sh
cargo build --release
# binary: target/release/bulkren  (bulkren.exe on Windows)
```

저널은 `~/.local/state/bulkren/journal`(Linux), `~/Library/Application Support/bulkren/journal`(macOS), `%LOCALAPPDATA%\bulkren\journal`(Windows)에 저장돼요. 위치를 바꾸려면 `BULKREN_JOURNAL_DIR`를 설정하세요.

## 사용법

촬영 날짜와 크기로 사진 이름 붙이기(미리보기 후 적용):

```console
$ bulkren -T '{exif_date:%Y-%m-%d_%H%M%S}_{width}x{height}{.ext}' --lower-ext photos/
  photos/IMG_1001.JPG  ->  2024-08-03_091500_4032x3024.jpg
  photos/IMG_1002.JPG  ->  2024-08-03_184012_3024x4032.jpg
  photos/IMG_1003.JPG  ->  2024-08-04_070255_4032x3024.jpg
3 to rename; preview only — re-run with --apply (-y) to rename
$ bulkren -T '{exif_date:%Y-%m-%d_%H%M%S}_{width}x{height}{.ext}' --lower-ext photos/ --apply
renamed 3 file(s). Undo with: bulkren undo
```

이름 정리하기(kebab case, ASCII, 소문자 확장자):

```console
$ bulkren docs/ --case kebab --ascii --lower-ext -y
  docs/Meeting Notes 1.txt   ->  meeting-notes-1.txt
  docs/Meeting Notes 2.txt   ->  meeting-notes-2.txt
  docs/Meeting Notes 10.txt  ->  meeting-notes-10.txt
  docs/Résumé Final.PDF      ->  resume-final.pdf
renamed 4 file(s). Undo with: bulkren undo
```

캡처 그룹 정규식과 카운터:

```console
$ bulkren docs/ -f '^meeting-notes-(\d+)$' -p 'notes_{n:02}_was$1' -y
  docs/meeting-notes-1.txt   ->  notes_01_was1.txt
  docs/meeting-notes-2.txt   ->  notes_02_was2.txt
  docs/meeting-notes-10.txt  ->  notes_03_was10.txt
renamed 3 file(s). Undo with: bulkren undo
```

한 번에 한 실행씩 되돌리기:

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

텍스트를 고쳐서 이름 바꾸기(여기서는 에디터에서 두 줄을 맞바꿨어요 — 안전한 맞바꾸기예요):

```console
$ bulkren edit docs/
  docs/Meeting Notes 1.txt  ->  Meeting Notes 2.txt
  docs/Meeting Notes 2.txt  ->  Meeting Notes 1.txt
2 to rename. Apply? [y/N] y
renamed 2 file(s). Undo with: bulkren undo
```

충돌이 있으면 아무것도 바꾸기 전에 멈춰요:

```console
$ bulkren docs -g 'Meeting Notes 1.txt' -T 'existing.txt' -y
  docs/Meeting Notes 1.txt  ->  existing.txt
  ! docs/Meeting Notes 1.txt: docs/existing.txt already exists (never overwritten)
1 to rename; 1 conflict(s) — nothing was renamed
```

## 라이선스

[Apache License 2.0](LICENSE-APACHE)과 [MIT 라이선스](LICENSE-MIT) 중 원하는 쪽을 골라 쓸 수 있어요.
