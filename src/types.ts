// 명령이 주고받는 형. Rust 에서 만든다(src-tauri/src/bindings.rs). 고치지 않는다: Rust 의 형을 고치고 npm run check

/** 화면이 담아 달라고 보내는 것. 자료의 글(comment, intro, entry)은 여기서 그때의 글을 읽어 사본으로 담는다.
 * quote 가 있으면 그 글자만 인용으로 담는다 */
export type AddReq = { "kind": "verse", from: number, to: number, versions: Array<string>, } | { "kind": "note", target: string, } | { "kind": "memo", body: string, } | { "kind": "comment", id: string, note: number, quote: string | null, } | { "kind": "intro", id: string, book: number, part: string, quote: string | null, } | { "kind": "entry", id: string, key: string, quote: string | null, };

export type Added = { collection: number, title: string, };

export type BackupLine = { name: string,
  /** 고친 때(1970-01-01부터 밀리초)와 크기(바이트) */
  modified: number, size: number, };

export type Block = { "kind": "heading", level: number, spans: Array<Span>, } | { "kind": "item", spans: Array<Span>, } | { "kind": "quote", spans: Array<Span>, } | { "kind": "para", spans: Array<Span>, } | { "kind": "image", name: string, alt: string, };

/** 책 하나와 장마다의 절 수(기준 장절). 화면이 장의 마지막 절을 알려고 장을 읽지 않게 */
export type BookView = { verses: Array<number>, num: number,
  /** USFM 3글자 코드 */
  code: string, ko_abbr: string, ko_name: string, en_name: string,
  /** SBL 약어 */
  en_abbr: string,
  /** 기준 장절의 장 수 */
  chapters: number, };

export type CItemView = { id: number, kind: ItemKind, label: string, preview: string,
  /** 내 글(memo)의 글 */
  body?: string,
  /** 노트 대상(note), 기준 절 범위(verse, 주석 문단) */
  target?: string, range?: [number, number], };

export type CatalogLine = { status: Status, id: string, title: string, kind: string, language: string, series: string, about: string,
  /** 서재에서 읽는 항목 수(역본처럼 셀 것이 없으면 0) */
  items: number,
  /** 만든 날(YYYY-MM-DD). 새 판인지는 이것으로 본다 */
  made: string, source: string, license: string,
  /** 자료 파일 형식(import::FORMAT) */
  format: string,
  /** 이 자료를 읽을 수 있는 가장 낮은 앱 판(없으면 빈 글) */
  app: string,
  /** 받는 파일(gzip)의 바이트 수와 sha256 */
  size: number, sha256: string, url: string, };

export type Cell = { id: string, parts: Array<Part>,
  /** 이 역본에서는 앞 절에 함께 들어 있다(그 절 표기) */
  with: string | null, };

export type ChapterView = { rows: Array<VerseRow>, };

export type CollectState = {
  /** 지금 담는 모음(없으면 처음 담을 때 만든다) */
  current: number | null, list: Array<CollectionLine>, };

export type CollectionLine = { id: number, title: string, count: number, updated: number, };

export type Dist = { id: string, title: string,
  /** 대응 번역어가 있는 단어 수 */
  total: number, items: Array<[string, number]>,
  /** 목록에 다 싣지 못한 번역어의 종류 수 */
  rest: number, };

export type DocGroup = { id: string, title: string, kind: Kind, total: number, hits: Array<DocHit>, };

export type DocHit = {
  /** 여는 곳(이 절을 언급한 글과 같은 꼴) */
  item: MentionItem,
  /** 제목(찾은 곳 표시)과 본문 토막 */
  title: Array<Run>, runs: Array<Run>, };

export type DocSearchView = { rule: string,
  /** 모든 자료에서 찾은 글 수 */
  total: number, groups: Array<DocGroup>, };

export type EntryLine = { key: string, title: string, group: string, preview: string, };

export type EntryList = { total: number, items: Array<EntryLine>, };

export type EntryView = {
  /** 자료 ID 와 이름 */
  id: string, source: string, key: string, title: string,
  /** 문헌의 묶음(사전은 빈 글) */
  group: string, aliases: Array<string>, blocks: Array<Block>, };

export type Hit = { anchor: number, label: string, runs: Array<Run>, };

export type ImportCheck = {
  /** 검증한 폴더(manifest.json 을 골랐으면 그 폴더) */
  dir: string, id: string, title: string,
  /** 오류가 있으면 없다 */
  kind: Kind | null, errors: Array<string>, warnings: Array<string>, notes: Array<string>,
  /** 같은 ID 의 자료가 이미 서가에 있다(그 제목) */
  exists: string | null,
  /** 서가에서 열지 못한 같은 이름의 파일이 있다(그 파일 이름) */
  unopened: string | null, };

export type IntroName = { part: string, title: string, };

export type IntroView = { source: string, title: string, author: string, blocks: Array<Block>,
  /** 주석 문단이 다루는 기준 절 범위(책 글에는 없다) */
  range?: [number, number], };

export type ItemKind = "verse" | "note" | "text" | "quote" | "memo";

export type KeepInfo = {
  /** 보관 폴더(내보내기). 백업 파일은 그 안의 백업 폴더에 둔다 */
  dir: string,
  /** 백업 파일 수와 가장 최근 백업 파일 이름 */
  backups: number, last: string | null, };

/** 자료 종류. manifest 와 자료 파일, 화면에는 우리말 이름(name)으로 적는다: 이름을 바꾸면 있는 자료를 읽지 못한다 */
export type Kind = "역본" | "원어분석" | "사전" | "주석" | "참조" | "문헌" | "책";

export type LibraryView = { dir: string, items: Array<ShelfItem>, problems: Array<string>,
  /** 서재에서 차례를 정한 적이 있다(서재 설정의 arranged) */
  arranged: boolean,
  /** 사용자가 고른 선반 표지 색(선반 이름 → 색 이름). 고르지 않은 선반은 없다 */
  hue: { [key in string]: string }, };

export type MentionGroup = { id: string, title: string, items: Array<MentionItem>, };

export type MentionItem = { "kind": "note", note: number, label: string, title: string, } | { "kind": "intro", book: number, part: string, title: string, } | { "kind": "entry", key: string, title: string, } | { "kind": "user_note", target: string, label: string, preview: string, };

/** 읽는 곳의 자리와 앞뒤 항목 */
export type Near = {
  /** 몇째 항목인가(1부터) */
  pos: number,
  /** 그 묶음 안에서 몇째인가(1부터. 묶음이 없으면 pos 와 같다). 목차를 그 자리부터 펼칠 때 쓴다 */
  in_group: number, total: number, prev: EntryLine | null, next: EntryLine | null, };

export type NoteCite = { from: number, to: number, label: string, };

export type NoteGroup = { id: string, title: string, items: Array<NoteItem>,
  /** 이 책에 붙은 글(서론, 연구 …)의 이름들 */
  intros: Array<IntroName>, };

export type NoteItem = {
  /** 주석 자료 안의 문단 번호(모음에 담을 때) */
  id: number,
  /** 범위 표기(예: "1:2~3") */
  label: string, title: string, author: string, blocks: Array<Block>, };

export type NoteLine = { target: string, label: string, preview: string, updated: number, };

export type NoteRec = { target: string,
  /** 대상 이름(예: "요 3:16", "G26 ἀγάπη", "백향목 · 성경 그림사전") */
  label: string, body: string,
  /** 1970년부터 밀리초 */
  created: number, updated: number,
  /** 글에서 읽은 태그와 성구(읽을 때 채운다) */
  tags: Array<string>, cites: Array<NoteCite>, };

/** 본문 한 칸의 한 조각. label 은 그 역본의 장절이 기준과 다르거나 한 칸에 여러 절이 있을 때만 붙는다. */
export type Part = { label: string | null, runs: Array<Run>,
  /** 원어분석 자료의 단어들(요청했을 때만) */
  words?: Array<Token>, };

export type Passage = { "kind": "chapter", book: number, chapter: number, } | { "kind": "verses", start: VerseRef, end: VerseRef, };

export type PeekView = { label: string, parts: Array<Part>, more: boolean, };

/** 받는 중(화면에 'fetch' 이벤트로) */
export type Progress = { id: string, done: number, total: number, };

/** 열람실에서 읽는 항목 하나와 그 자리(앞 편·다음 편) */
export type ReadView = { entry: EntryView, near: Near | null, };

export type Resolved = { "kind": "passage", passage: Passage, full_label: string, } | { "kind": "search", query: string, } | { "kind": "invalid", message: string, };

export type Run = { text: string, italic?: boolean, hit?: boolean, };

export type SearchView = { rule: string, total: number, by_book: Array<[number, number]>, hits: Array<Hit>, };

export type ShelfItem = { on: boolean,
  /** 사용자가 옮긴 선반 이름(옮기지 않았으면 빈 글) */
  shelf: string, id: string, kind: Kind, title: string, language: string, direction: string, source: string, license: string, made: string,
  /** 원어분석의 품사 코드 체계(없으면 빈 글) */
  morph: string,
  /** 서재의 선반 이름과 선반 안의 차례(manifest 의 series, series_order. 없으면 빈 글과 0) */
  series: string, series_order: number,
  /** 한두 줄 소개(manifest 의 about. 없으면 빈 글) */
  about: string,
  /** 서재에서 읽는 항목 수(사전·문헌·책의 항목, 주석의 책 글과 문단. 그 밖의 자료는 0) */
  items: number, };

export type Span = { text: string, bold: boolean, italic: boolean,
  /** "ref:JHN 3:16" 또는 "item:eword/H7225" */
  link?: string,
  /** 검색어에 맞는 곳(mark_hits 가 표시한다) */
  hit: boolean, };

export type Startup = { go: string | null, versions: Array<string> | null, };

export type Status = "get" | "have" | "newer" | "update_app";

export type StrongLine = { key: string, word: string, gloss: string, };

/** 원어 분석의 단어 하나. 원문(w) 말고는 모두 없을 수 있다. */
export type Token = {
  /** 원문. 비어 있으면 이 본문에는 없고 다른 본문(alt)에만 있는 단어 */
  w: string,
  /** 다른 본문의 표기. 빈 문자열이면 다른 본문에는 없는 단어 */
  alt?: string, lemma?: string, strong?: string, morph?: string, morph_text?: string,
  /** 대응 번역어: 역본 ID → 낱말 */
  gloss: { [key in string]: string },
  /** 단락 표시(히브리어 ס, פ 등). 낱말이 아니다 */
  mark: boolean,
  /** 품사 코드를 자료의 코드 체계로 푼 말(읽을 때 채운다. 자료 파일에는 없다) */
  morph_full?: string,
  /** 같은 풀이의 줄임말 꼴(명남단연). 원본 줄임말(morph_text)과 다를 수 있다 */
  morph_short?: string, };

export type Unsaved = {
  /** 무엇의 글인지(노트 · 요 3:16 등)와 그 글 */
  what: string, text: string, };

export type UseLine = { anchor: number,
  /** 그 자료의 장절(예: "창 1:1") */
  label: string, w: string,
  /** 이 본문에는 없고 다른 본문에만 있는 단어 */
  alt_only: boolean, gloss: { [key in string]: string },
  /** 읽는 역본의 그 절 본문(version 을 주었을 때) */
  text?: string, };

export type VerseRef = { book: number, chapter: number, verse: number, };

export type VerseRow = { verse: number, cells: Array<Cell>, };

export type VerseVersion = { id: string, title: string, parts: Array<Part>, };

export type VerseView = { label: string, versions: Array<VerseVersion>,
  /** 원어분석(parts 마다 words 가 있다) */
  original: Array<VerseVersion>, notes: Array<NoteGroup>, xrefs: Array<XrefView>,
  /** 이 절을 언급한 글: 자료(주석, 사전, 문헌)마다 */
  mentions: Array<MentionGroup>, };

export type WordStudy = { strong: string,
  /** 가장 많이 쓰인 원형 */
  lemma: string | null,
  /** 단어를 찾은 원어분석 자료(이름) */
  sources: Array<string>,
  /** 단어 수, 절 수 */
  total: number, verses: number,
  /** 책마다 단어 수 */
  by_book: Array<[number, number]>,
  /** 원문 형태와 횟수(많은 순) */
  forms: Array<[string, number]>,
  /** 역본마다 대응 번역어와 횟수(많은 순) */
  dist: Array<Dist>,
  /** book 으로 거른 용례 수와 그중 offset 부터의 한 쪽 */
  shown: number, uses: Array<UseLine>, };

export type XrefGroupView = { label: string, refs: Array<XrefRef>, };

export type XrefRef = { from: number, to: number,
  /** 예: "잠 8:22-24", "수 14:1-21:45" */
  label: string, };

export type XrefView = { id: string, title: string, groups: Array<XrefGroupView>, };
