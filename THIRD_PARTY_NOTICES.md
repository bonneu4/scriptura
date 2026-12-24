# 제3자 고지

Scriptura의 코드는 MIT 라이선스(`LICENSE`)입니다. 성경 본문, 사전, 주석 같은 자료는 설치 파일에 함께 들어 있습니다. 이용 조건은 자료마다 다릅니다.

## 앱에 들어가는 글꼴 (SIL Open Font License 1.1)

npm 패키지로 가져와 앱에 넣습니다.

| 글꼴 | 패키지 |
|---|---|
| Pretendard | `pretendard` |
| 마루 부리(MaruBuri) | `@kfonts/maruburi` |
| Source Serif 4 | `@fontsource-variable/source-serif-4` |
| Gentium Plus | `@fontsource/gentium-plus` |
| Noto Serif Hebrew | `@fontsource-variable/noto-serif-hebrew` |

각 글꼴의 저작권과 전문은 `node_modules/<패키지>/` 안의 라이선스 파일에 있습니다.

## 코드 의존성

- Rust 꾸러미: Tauri 2와 그 의존성, rusqlite(SQLite), ureq와 rustls(자료 받기), sha2, flate2 등. 대부분 MIT 또는 Apache-2.0이고, 일부는 Unicode-3.0, MPL-2.0(파일 단위), BSD, ISC, Zlib, CDLA-Permissive-2.0(webpki-roots의 인증서 목록)입니다. 목록은 `cargo metadata`로 볼 수 있습니다.
- npm 꾸러미: `@tauri-apps/api`, `@tauri-apps/cli`, TypeScript, Vite와 그 의존성. 목록은 `package-lock.json`에 있습니다.

## 설치 파일에 든 자료

각 파일의 머리말에도 출처와 저작권이 적혀 있습니다.

| 자료 | 출처 | 이용 조건 |
|---|---|---|
| 개역한글 | 개역한글판(대한성서공회, 1961) | 퍼블릭 도메인(저작재산권 2011년 12월 31일 소멸) |
| King James Version | King James Version | 퍼블릭 도메인 |
| 히브리어 구약 (OSHB) | [OpenScriptures Hebrew Bible](https://github.com/openscriptures/morphhb), 본문은 Westminster Leningrad Codex | 본문은 퍼블릭 도메인, 형태 분석과 Strong 번호는 CC BY 4.0 |
| 헬라어 신약 (공인본문 1550) | [Maurice A. Robinson의 분해 본문](https://github.com/byztxt/greektext-textus-receptus) | 퍼블릭 도메인 |
| 성경 연쇄 참조 (TSK) | Treasury of Scripture Knowledge | 원문은 퍼블릭 도메인 |
| 에테리얼 원어 사전 | [STEPBible](https://www.STEPBible.org)(CC BY 4.0, 한글로 옮기고 고쳤음), OpenScriptures Hebrew Bible(CC BY 4.0), Strong 사전(1890, 퍼블릭 도메인) | 저작자 본느. CC BY-NC-SA 4.0 |
| 에테리얼 성경 주석, 에테리얼 성경 사전 | 본느 | CC BY-NC-SA 4.0 |

STEPBible은 에테리얼 원어 사전의 세분 번호와 형태, 뜻의 바탕, 신약 낱말의 세분 번호에 씁니다. CC BY 자료를 다시 배포할 때는 출처를 밝혀야 합니다.
