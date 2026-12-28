# 개발

## 구성

| 경로 | 내용 |
|---|---|
| `crates/core` | 코어(Rust): 66권과 별칭, 기준 장절표, 절 주소, 성구·검색어 해석, 품사 코드 풀이 |
| `crates/library` | 자료(Rust): 자료 파일(`*.scriptura`, SQLite) 만들기·읽기·검색, 사용자 데이터(노트, 모음). 명령줄 `scriptura-import` |
| `src-tauri` | 앱 틀(Tauri 2). 화면이 부르는 명령은 `src-tauri/src/lib.rs` 머리에 있다 |
| `src`, `index.html` | 화면(TypeScript): `views/` 작업 화면, `panel/` 연구 칸, `ui/` 부품, `i18n/` 화면 글(언어마다 한 파일), `styles/`(토큰은 `tokens.css`). `types.ts`는 Rust의 형에서 만든다 |
| `tools/` | 검사(`check.mjs`, 명령 견주기 `commands.mjs`), 앱 시험(`e2e.mjs`, 이야기마다 `e2e/`의 한 파일), 판 번호(`version.mjs`), 자료 지키기(`library-guard.mjs`), 주석 원고 변환기(`convert/`) |
| `tools/gen-basis.mjs` | 개역 중간 형식 → 기준 장절표(`crates/core/src/basis.rs`) |
| `assets/icon*.svg` | 아이콘 원본. 48px 이하는 `icon-small.svg` |

## 준비

- Node 24, Rust(stable, MSVC), Windows에서는 VS 2022 Build Tools의 "C++를 사용한 데스크톱 개발"
- `npm install`
- Rust 빌드는 PowerShell에서 한다(Git Bash에서는 `cargo`가 Git의 `link`를 잡는다).

## 자료 넣기

```
# 원본 → 중간 형식(data/intermediate/<id>/)
node tools/convert/knowledge-commentary.mjs <주석 원고 폴더> data/intermediate   # 성경 주석
#   사전·책·원어 본문(OSHB 구약, 공인본문 신약)을 중간 형식으로 만드는 도구는 이 저장소에 없다.
#   중간 형식(manifest.json + data.jsonl)과 검증 규칙은 crates/library/src/import/ 를 본다.

# 중간 형식 → 자료 서가(검증 리포트를 보여 주고, 오류가 없으면 넣는다)
cargo run -p scriptura-library --bin scriptura-import -- data/intermediate/<id>
#   경고를 확인했으면 --yes, 같은 ID를 바꾸려면 --replace(앱을 닫고)
```

앱에서는 서재 → 「자료 받기」 화면 아래의 「폴더에서 넣기…」를 누르거나 중간 형식 폴더를 창에 끌어다 놓는다. 명령줄로 넣었거나 서가 폴더에 파일을 직접 넣었으면 「다시 읽기」를 누른다.

| | 기본 경로 | 바꾸기 |
|---|---|---|
| 자료 서가 | `%APPDATA%\app.scriptura.desktop\library` | `SCRIPTURA_LIBRARY` |
| 사용자 데이터 | `%APPDATA%\app.scriptura.desktop\user.db` (macOS `~/Library/Application Support/…`, Linux `~/.local/share/…`) | `SCRIPTURA_USER` |
| 보관 폴더(내보내기, 하루 한 번 자동 백업) | `문서\Scriptura` | 앱의 설정 → 보관과 백업, `SCRIPTURA_KEEP` |

사용자 데이터 파일 옆에는 창 자리(`window.json`), 화면 언어(`lang.txt`, 화면이 뜨기 전에 만드는 글에 쓴다)와 기록(`logs\scriptura.log`, 1MB 넘으면 `scriptura.1.log`로 돌린다)이 있다.
보관 폴더에는 `백업`(설정 → 보관과 백업 → 「백업 되살리기…」로 되살린다), `복구`(저장하지 못한 글), `자료 점검`(자료 체크섬)이 생긴다.

## 자료 올리기(앱의 「자료 받기」)

앱은 [scriptura-data](https://github.com/bonneu4/scriptura-data) 저장소의 `catalog.json`을 읽고, 거기 적힌 주소(릴리스 첨부)에서 파일을 받는다. 시험할 때는 `SCRIPTURA_CATALOG`로 목록 주소를 바꾼다(`http://127.0.0.1:`).

1. 자료를 고쳤으면 manifest의 `made`를 바꿔 다시 넣는다. 소개는 manifest의 `about`(한두 줄)에 적는다.
2. `node tools/catalog.mjs <빈 폴더> --prev <지난 catalog.json>` (처음에는 `--prev` 없이). 올릴 파일과 새 `catalog.json`이 생긴다.
3. 알려 준 파일을 올린다. 작은 자료(수 MB 안쪽)는 scriptura-data의 `files/`에 넣는다(2번에 `--base https://raw.githubusercontent.com/bonneu4/scriptura-data/main/files/`). 큰 자료는 릴리스(`data-<날짜>`)에 첨부한다(`--base` 없이).
4. `catalog.json`을 scriptura-data의 main에 커밋하고 올린다(`files/`는 같은 커밋에). 릴리스 파일은 먼저 올려야 받기가 깨지지 않는다.

## 자료 지키기

자료 서가의 파일(`.scriptura`)이 깨지거나 없어지지 않았는지 본다. 자료 파일은 읽기만 한다.

```
node tools/library-guard.mjs                 # 지난 체크섬과 견준다(바뀐 것, 없어진 것, 새 것)
node tools/library-guard.mjs --save          # 자료를 넣거나 바꾼 뒤 새로 기록한다
node tools/library-guard.mjs --copy <폴더>    # 다른 디스크에 사본을 맞춘다(다른 파일만 복사하고 체크섬으로 확인)
```

## 실행과 확인

```
npm run check                # 한 번에 검사: CLAUDE.md 규칙과 명암, 명령의 이름·인자, 화면 타입, 린트, 화면 시험, clippy(경고도 실패), Rust 테스트. PowerShell 에서
npm run check -- --rules     # 규칙만
npm test                     # 화면 시험만(src/**/*.test.ts)
cargo test --workspace       # 코어·자료 테스트
cargo test -p scriptura-library --test morph_data -- --ignored --nocapture   # OSHB·공인본문 품사 코드가 모두 풀리는지 보기
cargo test -p scriptura-library --test cite_data -- --ignored --nocapture    # 성구 표기 찾기를 실제 자료에 돌려 보기
npm run build                # 화면 타입 검사와 빌드
npm run tauri dev            # 앱 실행
npm run tauri build          # 설치 파일 만들기(자료 없이)
npm run installer            # 자료(data\*.scriptura)를 넣은 설치 파일. 처음 열 때 서가가 비어 있으면 그 자료로 채운다
node tools/e2e.mjs           # 실제 앱 시험: npx tauri build --debug --no-bundle 뒤에. 빠르기와 세 밝기 화면, 노트를 잃지 않는가, 영어 화면, 자료 받기, 단추 정렬
node tools/e2e.mjs notes     # 고른 이야기만(speed, notes, english, fetch, align)
node tools/version.mjs <판>  # 판 번호를 모든 곳에 같게
```

특정 구절로 열기: `Scriptura.exe --go "요 3:16" --versions krv,kjv`

올리면 GitHub Actions(`.github/workflows/check.yml`)가 Windows 에서 `npm run check`를, macOS 와 Linux 에서 clippy 와 Rust 테스트를 돌린다.
명령이 주고받는 형(`src/types.ts`)은 `npm run check`의 Rust 테스트가 만든다. Rust의 형을 고치면 그 시험이 파일을 새로 쓰고 한 번 실패한다. 다시 돌려 화면 타입 검사까지 통과하면 함께 커밋한다.
코어와 화면에 함께 있는 규칙(성구 표기, 장 이름, Strong 번호)은 `crates/core/tests/shared.json`의 같은 사례로 양쪽을 시험한다. 규칙을 바꾸면 여기에 사례를 더한다.

## 화면 코드의 의존 방향

`ui` → `state`·`render` → `nav`·`events` → `panel`·`views` → `shell`·`palette` → `main`. 순환은 린트가 막는다.

- 다른 화면을 열 때: 화면끼리 가져오지 않고 `nav.ts`의 함수를 부른다. 몸통은 `main.ts`가 시작할 때 잇는다.
- 무엇을 바꾼 뒤: 다시 그릴 화면을 부르지 않고 `events.ts`로 알린다. 그리는 쪽이 듣는다.
- 저절로 저장되는 글 칸은 `autosave.ts`를 쓴다.

## 화면 언어 더하기

1. `src/i18n/`에 `ko.ts`를 본떠 언어 파일을 만든다(`Messages` 모양이라 빠진 글은 `tsc`가 알려 준다). `index.ts`의 `Lang`, `LANGS`, `T`, `locale`, 책 이름 함수에 더한다.
2. `crates/core/src/lang.rs`의 `Lang`, `tr!`, `pick`에 팔을 더한다. 컴파일러가 글을 더 적어야 할 곳을 모두 짚는다. 책 이름(`books.rs`)과 품사 풀이 표(`morph/`)에도 열을 더한다.
3. `tools/check.mjs`가 `src/i18n` 밖의 한글 문자열과 영어 파일의 한글을 막는다. 새 언어 파일도 그렇게 지키려면 거기에 더한다.

## 아이콘 만들기

```
npx tauri icon assets/icon.svg                              # src-tauri/icons 전체(android, ios 폴더는 지운다)
npx tauri icon assets/icon-small.svg -p 16,24,32,48 -o <임시 폴더>
npx tauri icon assets/icon.svg -p 256 -o <임시 폴더>
```

`icon.ico`를 16·24·32·48(작은 원본)과 64·256(큰 원본)으로 다시 묶고, `32x32.png`는 작은 원본의 것으로 바꾼다.
