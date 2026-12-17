# Monetization — bulkren

## English

**Who pays:** photographers, video editors, archivists, office workers and engineers who regularly clean up large folders (photo dumps, scanned drawings, site photos, export files) and want a renamer they can trust not to destroy anything. Developers who live in the terminal will mostly use the free CLI.

**Model:** free CLI + paid **bulkren Pro** desktop GUI (drag a folder in, see the live preview, undo button), sold as a one-time license on Gumroad, itch.io or the Microsoft Store. Optional sponsorship for the CLI.

**Suggested price:** Pro GUI $15 one-time (personal), $39 one-time (commercial / per seat). Revisit after the first sales.

**Pro ideas:**
1. GUI with live preview, saved rename presets ("Site photos → {exif_date}_{parent}_{n:03}") and a history panel with one-click undo of any past run.
2. More media metadata: video creation date and duration, camera model, GPS place name from a local offline database, audio tags.
3. Watch-folder mode: automatically rename new files dropped into a folder using a preset (e.g. scanner or camera import folder).

**To do before launch (your steps):**
- [ ] Push the repo (private) and publish release binaries for Windows, macOS and Linux.
- [ ] Decide which features stay free and build the Pro GUI separately.
- [ ] Create the store page (Gumroad / itch.io / Microsoft Store); check each store's current fees, tax handling and signing requirements yourself.
- [ ] Test on real photo folders from a few different cameras and phones (EXIF variations), and on Windows paths.
- [ ] Record a short GIF of `bulkren edit` and `bulkren undo` for the store page and README.
- [ ] Set up a support email and a refund policy.

## 한국어

**누가 돈을 내나요:** 사진가, 영상 편집자, 아카이브 담당자, 사무직, 엔지니어처럼 큰 폴더(사진 묶음, 스캔한 도면, 현장 사진, 내보낸 파일)를 자주 정리하고, 아무것도 망가뜨리지 않는다고 믿을 수 있는 이름 변경 도구가 필요한 사람들이에요. 터미널을 주로 쓰는 개발자는 대부분 무료 CLI를 쓸 거예요.

**모델:** 무료 CLI + 유료 **bulkren Pro** 데스크톱 GUI(폴더를 끌어다 놓고, 실시간 미리보기를 보고, 되돌리기 버튼을 쓰는 형태)예요. Gumroad, itch.io, Microsoft Store에서 1회 구매 라이선스로 팔아요. CLI는 선택적으로 후원을 받아요.

**권장 가격:** Pro GUI 개인용 1회 $15, 상업용(사용자 1명당) 1회 $39. 첫 판매 이후 다시 검토하세요.

**Pro 아이디어:**
1. 실시간 미리보기, 저장해 두는 이름 규칙 프리셋("현장 사진 → {exif_date}_{parent}_{n:03}"), 과거 실행을 클릭 한 번으로 되돌리는 기록 패널이 있는 GUI.
2. 더 많은 미디어 메타데이터: 동영상 생성 날짜와 길이, 카메라 모델, 로컬 오프라인 데이터베이스를 이용한 GPS 장소 이름, 오디오 태그.
3. 감시 폴더 모드: 폴더에 새로 들어온 파일을 프리셋으로 자동으로 이름 변경(예: 스캐너나 카메라 가져오기 폴더).

**출시 전 할 일(직접 하실 일):**
- [ ] 저장소를 비공개로 푸시하고 Windows, macOS, Linux용 릴리스 바이너리를 게시하세요.
- [ ] 어떤 기능을 무료로 둘지 정하고 Pro GUI는 따로 만드세요.
- [ ] 스토어 페이지(Gumroad / itch.io / Microsoft Store)를 만드세요. 각 스토어의 현재 수수료, 세금 처리, 서명 요구 사항은 직접 확인하세요.
- [ ] 여러 카메라와 휴대폰으로 찍은 실제 사진 폴더(EXIF 차이)와 Windows 경로에서 테스트하세요.
- [ ] 스토어 페이지와 README에 쓸 `bulkren edit`, `bulkren undo` 짧은 GIF를 녹화하세요.
- [ ] 지원용 이메일과 환불 정책을 정하세요.
