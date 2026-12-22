//! 자료 모음 명령: 모음과 조각, 마크다운 내보내기

use crate::keep::check_stamp;
use crate::views::{bad_verse, err, no_folder, no_write, note_head};
use crate::{lock, with_notes, State};
use scriptura_core::{span_label, tr, VerseRef};
use scriptura_library::collect::{next_verse, CItem, CollectionLine, Piece};
use scriptura_library::files::write_atomic;
use scriptura_library::markdown::plain_text;
use scriptura_library::notes::{check_target, demote, NoteRec, Notes, PREVIEW};
use scriptura_library::reader::NotePiece;
use scriptura_library::text::{clip, is_strong};
use scriptura_library::{Kind, Library, Store};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

pub(crate) const COLLECT_CURRENT: &str = "collect_current";

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct CollectState {
    /// 지금 담는 모음(없으면 처음 담을 때 만든다)
    pub(crate) current: Option<i64>,
    pub(crate) list: Vec<CollectionLine>,
}

pub(crate) fn current_collection(n: &Notes) -> Option<i64> {
    let id: i64 = n.setting(COLLECT_CURRENT).ok().flatten()?.parse().ok()?;
    n.collection_title(id).is_ok().then_some(id)
}

fn set_current_collection(n: &Notes, id: i64) -> Result<(), String> {
    n.set_setting(COLLECT_CURRENT, &id.to_string()).map_err(err)
}

pub(crate) fn collect_state(n: &Notes) -> Result<CollectState, String> {
    Ok(CollectState { current: current_collection(n), list: n.collections()? })
}

#[tauri::command]
pub(crate) fn collect_list(state: tauri::State<State>) -> Result<CollectState, String> {
    with_notes(&state, collect_state)
}

#[tauri::command]
pub(crate) fn collect_open(state: tauri::State<State>, id: i64) -> Result<CollectState, String> {
    with_notes(&state, |n| {
        n.collection_title(id)?;
        set_current_collection(n, id)?;
        collect_state(n)
    })
}

#[tauri::command]
pub(crate) fn collect_new(state: tauri::State<State>, title: String) -> Result<CollectState, String> {
    with_notes(&state, |n| {
        let id = n.collection_new(&title)?;
        set_current_collection(n, id)?;
        collect_state(n)
    })
}

#[tauri::command]
pub(crate) fn collect_rename(state: tauri::State<State>, id: i64, title: String) -> Result<CollectState, String> {
    with_notes(&state, |n| {
        n.collection_rename(id, &title)?;
        collect_state(n)
    })
}

#[tauri::command]
pub(crate) fn collect_delete(state: tauri::State<State>, id: i64) -> Result<CollectState, String> {
    with_notes(&state, |n| {
        n.collection_delete(id)?;
        collect_state(n)
    })
}

/// 화면이 담아 달라고 보내는 것. 자료의 글(comment, intro, entry)은 여기서 그때의 글을 읽어 사본으로 담는다.
/// quote 가 있으면 그 글자만 인용으로 담는다
#[derive(Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum AddReq {
    Verse { from: u32, to: u32, versions: Vec<String> },
    Note { target: String },
    Memo { body: String },
    Comment { id: String, note: i64, quote: Option<String> },
    Intro { id: String, book: u8, part: String, quote: Option<String> },
    Entry { id: String, key: String, quote: Option<String> },
}

fn text_piece(title: String, source: String, author: String, body: String, range: Option<(u32, u32)>, quote: Option<String>) -> Piece {
    let quoted = quote.map(|q| q.trim().to_string()).filter(|q| !q.is_empty());
    Piece::Text { title, source, author, quote: quoted.is_some(), body: quoted.unwrap_or(body), range }
}

fn note_text(s: &Store, p: NotePiece, quote: Option<String>) -> Piece {
    let source = s.info.title.clone();
    match p {
        NotePiece::Note(n) => text_piece(note_head(&n), source, n.author, n.body, Some((n.from, n.to)), quote),
        NotePiece::Intro(i) => text_piece(i.title, source, i.author, i.body, None, quote),
    }
}

fn not_found() -> String {
    tr!(ko: "항목을 찾지 못했어요.", en: "Couldn't find the entry.")
}

/// 담을 조각을 만든다. 절, 노트, 내 글은 자료를 읽지 않으므로 서가를 잡지 않는다(검색 중이어도 기다리지 않게)
fn add_piece(state: &State, req: AddReq) -> Result<Piece, String> {
    Ok(match req {
        AddReq::Verse { from, to, versions } => Piece::Verse { from, to, versions },
        AddReq::Note { target } => {
            check_target(&target)?;
            Piece::Note { target }
        }
        AddReq::Memo { body } => Piece::Memo { body },
        AddReq::Comment { id, note, quote } => {
            let lib = lock(&state.lib);
            let s = lib.need(&id)?;
            let n = s.note(note).map_err(err)?.ok_or_else(|| tr!(ko: "주석 문단을 찾지 못했어요.", en: "Couldn't find the commentary paragraph."))?;
            note_text(s, NotePiece::Note(n), quote)
        }
        AddReq::Intro { id, book, part, quote } => {
            let lib = lock(&state.lib);
            let s = lib.need(&id)?;
            let i = s.intro(book, &part).map_err(err)?.ok_or_else(|| tr!(ko: "책 글을 찾지 못했어요.", en: "Couldn't find the book text."))?;
            note_text(s, NotePiece::Intro(i), quote)
        }
        // 서재 열람실은 목차의 키 그대로 보낸다(주석은 문단이나 책 글의 키)
        AddReq::Entry { id, key, quote } => {
            let lib = lock(&state.lib);
            let s = lib.need(&id)?;
            if s.info.kind == Kind::Commentary {
                return Ok(note_text(s, s.note_piece(&key).map_err(err)?.ok_or_else(not_found)?, quote));
            }
            let e = s.entry(&key).map_err(err)?.ok_or_else(not_found)?;
            let title = if is_strong(&e.key) { format!("{} · {}", e.title, e.key) } else { e.title };
            text_piece(title, s.info.title.clone(), String::new(), e.body, None, quote)
        }
    })
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct Added {
    pub(crate) collection: i64,
    pub(crate) title: String,
}

/// 지금 담는 모음 끝에 담는다(모음이 없으면 "새 모음"을 만든다)
#[tauri::command]
pub(crate) fn collect_add(state: tauri::State<State>, req: AddReq) -> Result<Added, String> {
    let piece = add_piece(&state, req)?;
    with_notes(&state, |n| {
        let c = match current_collection(n) {
            Some(c) => c,
            None => {
                let c = n.collection_new("")?;
                set_current_collection(n, c)?;
                c
            }
        };
        n.collect_add(c, piece)?;
        Ok(Added { collection: c, title: n.collection_title(c)? })
    })
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub(crate) enum ItemKind {
    Verse,
    Note,
    Text,
    /// 자료의 글에서 고른 글자만
    Quote,
    Memo,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(optional_fields))]
pub(crate) struct CItemView {
    pub(crate) id: i64,
    pub(crate) kind: ItemKind,
    pub(crate) label: String,
    pub(crate) preview: String,
    /// 내 글(memo)의 글
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) body: Option<String>,
    /// 노트 대상(note), 기준 절 범위(verse, 주석 문단)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) range: Option<(u32, u32)>,
}

/// 모음에 담긴 노트 조각들의 지금 노트(지운 노트는 None)
fn item_notes(n: &Notes, items: &[CItem]) -> Result<BTreeMap<String, Option<NoteRec>>, String> {
    items
        .iter()
        .filter_map(|i| match &i.piece {
            Piece::Note { target } => Some(target),
            _ => None,
        })
        .map(|t| Ok((t.clone(), n.get(t).map_err(err)?)))
        .collect()
}

#[tauri::command(async)]
pub(crate) fn collect_items(state: tauri::State<State>, id: i64) -> Result<Vec<CItemView>, String> {
    let (items, notes) = with_notes(&state, |n| {
        let items = n.collection_items(id)?;
        let notes = item_notes(n, &items)?;
        Ok((items, notes))
    })?;
    let lib = lock(&state.lib);
    Ok(items.into_iter().map(|i| item_view(&lib, &notes, i)).collect())
}

/// 모음 화면의 조각 한 칸
fn item_view(lib: &Library, notes: &BTreeMap<String, Option<NoteRec>>, item: CItem) -> CItemView {
    let view = |kind, label, preview| CItemView { id: item.id, kind, label, preview, body: None, target: None, range: None };
    match item.piece {
        Piece::Verse { from, to, versions } => {
            let title = |id: &String| lib.get(id).map(|s| s.info.title.clone()).unwrap_or_else(|| tr!(ko: "{id}(없는 자료)", en: "{id} (missing)"));
            let preview = versions.iter().map(title).collect::<Vec<_>>().join(", ");
            CItemView { range: Some((from, to)), ..view(ItemKind::Verse, span_label(from, to), preview) }
        }
        Piece::Note { target } => {
            let name = tr!(ko: "노트", en: "Note");
            let v = match notes.get(&target).and_then(Option::as_ref) {
                Some(r) => view(ItemKind::Note, format!("{name} · {}", r.label), clip(&r.body, PREVIEW)),
                None => view(ItemKind::Note, name, tr!(ko: "(지운 노트예요. 내보낼 때 빠져요)", en: "(This note was deleted. It's left out when exporting.)")),
            };
            CItemView { target: Some(target), ..v }
        }
        Piece::Text { title, source, body, quote, range, .. } => {
            let v = if quote {
                view(ItemKind::Quote, tr!(ko: "인용 · {title}", en: "Quote · {title}"), clip(&body, PREVIEW))
            } else {
                view(ItemKind::Text, title, clip(&plain_text(&body), PREVIEW))
            };
            CItemView { range, preview: format!("{source} · {}", v.preview), ..v }
        }
        Piece::Memo { body } => CItemView { body: Some(body), ..view(ItemKind::Memo, tr!(ko: "내 글", en: "My text"), String::new()) },
    }
}

#[tauri::command]
pub(crate) fn collect_place(state: tauri::State<State>, item: i64, to: usize) -> Result<(), String> {
    with_notes(&state, |n| n.collect_place(item, to))
}

#[tauri::command]
pub(crate) fn collect_remove(state: tauri::State<State>, item: i64) -> Result<(), String> {
    with_notes(&state, |n| n.collect_remove(item))
}

#[tauri::command]
pub(crate) fn collect_memo(state: tauri::State<State>, item: i64, body: String) -> Result<(), String> {
    with_notes(&state, |n| n.collect_update(item, &Piece::Memo { body }))
}

/// 역본 본문의 보충어 표시(<i>)를 마크다운 기울임으로
pub(crate) fn verse_md_text(text: &str) -> String {
    text.replace("<i>", "*").replace("</i>", "*")
}

/// 기준 절 a부터 b까지 차례대로(책의 끝에서 멈춘다)
fn verses_between(a: VerseRef, b: VerseRef) -> impl Iterator<Item = VerseRef> {
    std::iter::successors(Some(a), |r| next_verse(r.id()).and_then(VerseRef::from_id)).take_while(move |r| *r <= b)
}

/// 구절 하나를 역본마다 한 문단으로: "**개역한글**\n**16** 하나님이 … **17** …"
pub(crate) fn verse_markdown(lib: &Library, from: u32, to: u32, versions: &[String]) -> Result<String, String> {
    let (Some(a), Some(b)) = (VerseRef::from_id(from), VerseRef::from_id(to)) else { return Err(bad_verse()) };
    let mut out = Vec::new();
    for id in versions {
        let Some(store) = lib.get(id) else {
            out.push(tr!(ko: "**{id}** (자료 서가에 없어요)", en: "**{id}** (not in the library)"));
            continue;
        };
        let mut seen = HashSet::new();
        let mut parts = Vec::new();
        for r in verses_between(a, b) {
            for row in store.at_anchor(r.id()).map_err(err)? {
                if seen.insert(row.r.id()) {
                    let n = if row.r.chapter == a.chapter && row.r.book == a.book { row.r.verse.to_string() } else { row.r.cv() };
                    parts.push(format!("**{n}** {}", verse_md_text(&row.text)));
                }
            }
        }
        let body = if parts.is_empty() { tr!(ko: "(이 역본에는 없어요)", en: "(not in this version)") } else { parts.join(" ") };
        out.push(format!("**{}**  \n{body}", store.info.title));
    }
    Ok(out.join("\n\n"))
}

/// 모음 하나를 마크다운 한 편으로. 돌려주는 값 = (모음 이름, 글)
pub(crate) fn collection_markdown(state: &State, id: i64, when: &str) -> Result<(String, String), String> {
    let (title, items, notes) = with_notes(state, |n| {
        let items = n.collection_items(id)?;
        let notes = item_notes(n, &items)?;
        Ok((n.collection_title(id)?, items, notes))
    })?;
    if items.is_empty() {
        return Err(tr!(ko: "모음이 비어 있어요.", en: "The collection is empty."));
    }
    let lib = lock(&state.lib);
    let n = items.len();
    let mut out = tr!(ko: "# {title}\n\n{when} · 조각 {n}개\n", en: "# {title}\n\n{when} · {n} items\n");
    for i in &items {
        out.push('\n');
        match &i.piece {
            Piece::Verse { from, to, versions } => {
                out.push_str(&format!("## {}\n\n{}\n", span_label(*from, *to), verse_markdown(&lib, *from, *to, versions)?));
            }
            Piece::Note { target } => match notes.get(target).and_then(Option::as_ref) {
                Some(r) => {
                    let (l, body) = (&r.label, demote(r.body.trim_end()));
                    out.push_str(&tr!(ko: "## 노트 · {l}\n\n{body}\n", en: "## Note · {l}\n\n{body}\n"))
                }
                None => continue,
            },
            Piece::Text { title, source, author, body, quote, .. } => {
                let text = if *quote {
                    body.lines().map(|l| format!("> {l}").trim_end().to_string()).collect::<Vec<_>>().join("\n")
                } else {
                    demote(body.trim_end())
                };
                let by = if author.is_empty() { String::new() } else { tr!(ko: " · 글: {author}", en: " · by {author}") };
                let q = if *quote { tr!(ko: "인용 · ", en: "Quote · ") } else { String::new() };
                out.push_str(&tr!(ko: "## {q}{title}\n\n{text}\n\n*출처: {source}{by}*\n", en: "## {q}{title}\n\n{text}\n\n*Source: {source}{by}*\n"));
            }
            Piece::Memo { body } => out.push_str(&format!("{}\n", body.trim_end())),
        }
    }
    Ok((title, out))
}

/// 모음을 마크다운으로(클립보드에 복사할 글)
#[tauri::command(async)]
pub(crate) fn collect_markdown(state: tauri::State<State>, id: i64, when: String) -> Result<String, String> {
    collection_markdown(&state, id, &when).map(|(_, md)| md)
}

/// 모음을 보관 폴더에 마크다운 파일로. 파일 이름 = Scriptura-모음-<이름>-<시각>.md
#[tauri::command(async)]
pub(crate) fn collect_export(state: tauri::State<State>, id: i64, stamp: String, when: String) -> Result<String, String> {
    check_stamp(&stamp)?;
    let (title, md) = collection_markdown(&state, id, &when)?;
    let dir = with_notes(&state, |n| Ok(n.keep_dir()))?;
    std::fs::create_dir_all(&dir).map_err(|e| no_folder(&dir, e))?;
    // 파일 이름에 쓸 수 없는 글자는 _ 로
    let safe: String = title
        .chars()
        .map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { '_' } else { c })
        .collect::<String>()
        .trim()
        .trim_end_matches('.')
        .chars()
        .take(60)
        .collect();
    let file = dir.join(format!("Scriptura-모음-{safe}-{stamp}.md"));
    write_atomic(&file, md.as_bytes()).map_err(|e| no_write(&file, e))?;
    Ok(file.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{add, make, state_with_notes};

    /// 담기 → 모음 화면 → 마크다운: 자료의 글은 담을 때의 사본, 노트와 구절은 내보낼 때의 것
    #[test]
    fn collected_pieces_become_one_document() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), "krv", "krv.scriptura");
        let dictionary = r#"{"format":"scriptura/1","id":"dic","kind":"사전","title":"사전 이름","language":"ko","source":"시험","license":"시험","made":"2026-12-01"}"#;
        add(dir.path(), "dic.scriptura", dictionary, &[r###"{"key":"G26","title":"아가페","body":"## 뜻\n\n사랑"}"###]);
        let state = state_with_notes(dir.path());
        let save = |body| with_notes(&state, |n| n.save("verse:43001001", "", body)).unwrap();
        save("처음 노트");
        let id = with_notes(&state, |n| n.collection_new("설교: 1/2")).unwrap();
        for req in [
            AddReq::Memo { body: "## 개요".into() },
            AddReq::Verse { from: 43001001, to: 43001001, versions: vec!["krv".into(), "없음".into()] },
            AddReq::Note { target: "verse:43001001".into() },
            AddReq::Entry { id: "dic".into(), key: "G26".into(), quote: None },
            AddReq::Entry { id: "dic".into(), key: "G26".into(), quote: Some(" 사랑 ".into()) },
        ] {
            let piece = add_piece(&state, req).unwrap();
            with_notes(&state, |n| n.collect_add(id, piece)).unwrap();
        }
        assert!(add_piece(&state, AddReq::Entry { id: "dic".into(), key: "없음".into(), quote: None }).is_err());
        assert!(add_piece(&state, AddReq::Note { target: "틀림".into() }).is_err());
        save("고친 노트");

        let (title, md) = collection_markdown(&state, id, "때").unwrap();
        assert_eq!(title, "설교: 1/2");
        let want = "# 설교: 1/2\n\n때 · 조각 5개\n\n## 개요\n\n## 요 1:1\n\n**krv 제목**  \n**1** 태초에 말씀이 계시니라\n\n**없음** (자료 서가에 없어요)\n\n## 노트 · 요 1:1\n\n고친 노트\n\n## 아가페 · G26\n\n##### 뜻\n\n사랑\n\n*출처: 사전 이름*\n\n## 인용 · 아가페 · G26\n\n> 사랑\n\n*출처: 사전 이름*\n";
        assert_eq!(md, want);

        let items = with_notes(&state, |n| n.collection_items(id)).unwrap();
        let notes = with_notes(&state, |n| item_notes(n, &items)).unwrap();
        let shown: Vec<_> = items.into_iter().map(|i| item_view(&lock(&state.lib), &notes, i)).map(|v| (v.kind, v.label, v.preview)).collect();
        let row = |kind, label: &str, preview: &str| (kind, label.to_string(), preview.to_string());
        assert!(shown == [
            row(ItemKind::Memo, "내 글", ""),
            row(ItemKind::Verse, "요 1:1", "krv 제목, 없음(없는 자료)"),
            row(ItemKind::Note, "노트 · 요 1:1", "고친 노트"),
            row(ItemKind::Text, "아가페 · G26", "사전 이름 · 뜻 사랑"),
            row(ItemKind::Quote, "인용 · 아가페 · G26", "사전 이름 · 사랑"),
        ], "{:?}", shown.iter().map(|(_, l, p)| (l, p)).collect::<Vec<_>>());
    }
    use scriptura_core::verse_count;

    #[test]
    fn long_passage_is_not_cut() {
        let count = |a, b| verses_between(a, b).count();
        let all: usize = (1..=50).map(|c| usize::from(verse_count(1, c).unwrap())).sum();
        assert!(all > 1500);
        assert_eq!(count(VerseRef::new(1, 1, 1), VerseRef::new(1, 50, 26)), all);
        assert_eq!(count(VerseRef::new(43, 3, 16), VerseRef::new(43, 3, 16)), 1);
        // 책의 끝을 넘지 않는다
        assert_eq!(count(VerseRef::new(1, 50, 25), VerseRef::new(2, 1, 5)), 2);
    }
}
