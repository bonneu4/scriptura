//! 본문 읽기: 장, 절 연구, 주석 문단과 책 글, 참조 미리 보기

use crate::views::{bad_verse, err, md_blocks, mention_item, note_head, note_label};
use crate::views::{Cell, ChapterView, IntroName, IntroView, MentionGroup, MentionItem, NoteGroup, NoteItem, Part, PeekView, PEEK_MAX};
use crate::views::{VerseRow, VerseVersion, VerseView, XrefGroupView, XrefRef, XrefView};
use crate::{lock, with_notes, State};
use scriptura_core::{parse_query, span_label, tr, verse_count, Term, VerseRef, BOOKS};
use scriptura_library::text::highlight;
use scriptura_library::{Kind, Library, Row, Store};
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// 기준 장절 한 장을 고른 역본들로. hl = 표시할 검색어, words = 원어분석 칸에 단어들을 붙인다
#[tauri::command(async)]
pub(crate) fn chapter(
    state: tauri::State<State>,
    book: u8,
    chapter: u16,
    ids: Vec<String>,
    hl: Option<String>,
    words: Option<bool>,
) -> Result<ChapterView, String> {
    chapter_view(&lock(&state.lib), book, chapter, &ids, &hl_terms(hl.as_deref()), words.unwrap_or(false))
}

/// 고른 역본들의 절을 기준 장절로 줄을 맞춘다. with_words = 원어분석 칸에 단어들을 붙인다
fn chapter_view(lib: &Library, book: u8, chapter: u16, ids: &[String], terms: &[Term], with_words: bool) -> Result<ChapterView, String> {
    let mut rows: BTreeMap<u16, Vec<Cell>> = BTreeMap::new();
    for id in ids {
        let Some(store) = lib.get(id) else { continue };
        let mut cells: BTreeMap<u16, Cell> = BTreeMap::new();
        for row in store.basis_chapter(book, chapter).map_err(err)? {
            let a = VerseRef::from_id(row.anchor).ok_or_else(bad_verse)?;
            let b = VerseRef::from_id(row.anchor_to).ok_or_else(bad_verse)?;
            if a.chapter == chapter {
                let cell = cells.entry(a.verse).or_insert_with(|| Cell { id: id.clone(), parts: Vec::new(), with: None });
                let words = (with_words && store.has_tokens()).then(|| store.tokens(row.r.id())).transpose().map_err(err)?;
                cell.parts.push(Part { label: Some(row.r.cv()), runs: highlight(&row.text, terms), words });
            }
            // 이 역본의 한 절이 기준 여러 절에 걸치면, 뒤의 기준 절에는 "앞 절에 함께" 표시
            let from = if a.chapter == chapter { a.verse + 1 } else { 1 };
            let to = if b.chapter == chapter { b.verse } else if b.chapter > chapter { 999 } else { 0 };
            for v in from..=to.min(verse_count(book, chapter).unwrap_or(0)) {
                cells.entry(v).or_insert_with(|| Cell { id: id.clone(), parts: Vec::new(), with: Some(row.r.cv()) });
            }
        }
        // 장절 표기는 한 칸에 여러 절이 있거나 그 역본의 장절이 기준과 다를 때만 남긴다
        for (v, mut cell) in cells {
            if let [only] = cell.parts.as_mut_slice() {
                if only.label.as_deref() == Some(format!("{chapter}:{v}").as_str()) {
                    only.label = None;
                }
            }
            rows.entry(v).or_default().push(cell);
        }
    }
    Ok(ChapterView { rows: rows.into_iter().map(|(verse, cells)| VerseRow { verse, cells }).collect() })
}

/// 절 연구: 기준 절 하나에 걸린 모든 것
#[tauri::command(async)]
pub(crate) fn verse(state: tauri::State<State>, anchor: u32, hl: Option<String>) -> Result<VerseView, String> {
    let terms = hl_terms(hl.as_deref());
    let a = VerseRef::from_id(anchor).ok_or_else(bad_verse)?;
    // 노트 파일을 열지 못했으면 내 노트 묶음만 없다(자료 서가를 잡기 전에 읽는다)
    let user_notes: Vec<MentionItem> = with_notes(&state, |n| n.mentioning(anchor).map_err(err))
        .unwrap_or_default()
        .into_iter()
        .map(|l| MentionItem::UserNote { target: l.target, label: l.label, preview: l.preview })
        .collect();
    let lib = lock(&state.lib);
    let (original, versions) = bible_texts(&lib, &a, &terms)?.into_iter().partition(|v| lib.get(&v.id).is_some_and(Store::has_tokens));
    Ok(VerseView {
        label: format!("{} {}", BOOKS[a.book as usize - 1].cite_name(), a.cv()),
        versions,
        original,
        notes: commentaries(&lib, &a)?,
        xrefs: references(&lib, anchor)?,
        mentions: mentions(&lib, anchor, user_notes)?,
    })
}

/// 켜진 역본과 원어분석마다 그 절의 본문
fn bible_texts(lib: &Library, a: &VerseRef, terms: &[Term]) -> Result<Vec<VerseVersion>, String> {
    let mut out = Vec::new();
    for store in lib.active() {
        let rows = store.at_anchor(a.id()).map_err(err)?;
        if !rows.is_empty() {
            out.push(VerseVersion { id: store.info.id.clone(), title: store.info.title.clone(), parts: parts_of(store, &rows, a, terms)? });
        }
    }
    Ok(out)
}

/// 켜진 주석마다 그 절을 다루는 문단과 그 책의 글 이름
fn commentaries(lib: &Library, a: &VerseRef) -> Result<Vec<NoteGroup>, String> {
    let mut out = Vec::new();
    for store in lib.active().filter(|s| s.info.kind == Kind::Commentary) {
        let items: Vec<NoteItem> = store
            .notes_at(a.id())
            .map_err(err)?
            .into_iter()
            .map(|(id, n)| NoteItem { id, label: note_label(&n), blocks: md_blocks(&n.body, &[]), title: n.title, author: n.author })
            .collect();
        let intros: Vec<IntroName> =
            store.intros(a.book).map_err(err)?.into_iter().map(|i| IntroName { part: i.part, title: i.title }).collect();
        if !items.is_empty() || !intros.is_empty() {
            out.push(NoteGroup { id: store.info.id.clone(), title: store.info.title.clone(), items, intros });
        }
    }
    Ok(out)
}

/// 켜진 참조 자료마다 그 절에서 이어지는 묶음
fn references(lib: &Library, anchor: u32) -> Result<Vec<XrefView>, String> {
    let mut out = Vec::new();
    for store in lib.active().filter(|s| s.info.kind == Kind::Reference) {
        let groups: Vec<XrefGroupView> = store
            .xrefs_at(anchor)
            .map_err(err)?
            .into_iter()
            .map(|g| XrefGroupView {
                label: g.label,
                refs: g.to.into_iter().map(|(from, to)| XrefRef { from, to, label: span_label(from, to) }).collect(),
            })
            .collect();
        if !groups.is_empty() {
            out.push(XrefView { id: store.info.id.clone(), title: store.info.title.clone(), groups });
        }
    }
    Ok(out)
}

/// 그 절을 언급한 글: 내 노트 먼저, 그다음 켜진 자료마다
fn mentions(lib: &Library, anchor: u32, user_notes: Vec<MentionItem>) -> Result<Vec<MentionGroup>, String> {
    let mut out = vec![MentionGroup { id: String::new(), title: tr!(ko: "내 노트", en: "My notes"), items: user_notes }];
    for store in lib.active() {
        let items = store.mentions_at(anchor).map_err(err)?.into_iter().map(mention_item).collect();
        out.push(MentionGroup { id: store.info.id.clone(), title: store.info.title.clone(), items });
    }
    out.retain(|g| !g.items.is_empty());
    Ok(out)
}

pub(crate) fn hl_terms(hl: Option<&str>) -> Vec<Term> {
    hl.map(|h| parse_query(h).terms()).unwrap_or_default()
}

/// 주석 문단이 시작되는 절 번호들(본문 여백 표시)
#[tauri::command(async)]
pub(crate) fn comment_verses(state: tauri::State<State>, book: u8, chapter: u16) -> Result<Vec<u16>, String> {
    let lib = lock(&state.lib);
    let mut out = BTreeSet::new();
    for store in lib.active().filter(|s| s.info.kind == Kind::Commentary) {
        out.extend(store.noted_verses(book, chapter).map_err(err)?.into_iter().map(|id| (id % 1_000) as u16));
    }
    Ok(out.into_iter().collect())
}

#[tauri::command(async)]
pub(crate) fn note_item(state: tauri::State<State>, id: String, note: i64, hl: Option<String>) -> Result<Option<IntroView>, String> {
    let terms = hl_terms(hl.as_deref());
    let lib = lock(&state.lib);
    let store = lib.need(&id)?;
    Ok(store.note(note).map_err(err)?.map(|n| IntroView {
        source: store.info.title.clone(),
        title: note_head(&n),
        author: n.author,
        blocks: md_blocks(&n.body, &terms),
        range: Some((n.from, n.to)),
    }))
}

/// 기준 절 a 에 걸린 절들. 한 절뿐이고 번호가 같으면 장절 표기를 붙이지 않는다. 원어분석이면 단어를 붙인다.
pub(crate) fn parts_of(store: &Store, rows: &[Row], a: &VerseRef, terms: &[Term]) -> Result<Vec<Part>, String> {
    let many = rows.len() > 1;
    rows.iter()
        .map(|row| {
            let words = store.has_tokens().then(|| store.tokens(row.r.id())).transpose().map_err(err)?;
            Ok(Part { label: (many || row.r != *a).then(|| row.r.cv()), runs: highlight(&row.text, terms), words })
        })
        .collect()
}

#[tauri::command(async)]
pub(crate) fn peek(state: tauri::State<State>, id: String, from: u32, to: u32) -> Result<PeekView, String> {
    let (Some(a), Some(b)) = (VerseRef::from_id(from), VerseRef::from_id(to)) else { return Err(bad_verse()) };
    let lib = lock(&state.lib);
    let store = lib.need(&id)?;
    let mut parts = Vec::new();
    let mut seen = HashSet::new();
    let mut at = a.in_basis().then_some(from);
    let mut count = 0;
    let mut more = false;
    while let Some(id) = at.filter(|&id| id <= b.id()) {
        if count == PEEK_MAX {
            more = true;
            break;
        }
        for row in store.at_anchor(id).map_err(err)? {
            // 한 절이 기준 여러 절에 걸치면 한 번만
            if seen.insert(row.r.id()) {
                parts.push(Part { label: Some(row.r.cv()), runs: highlight(&row.text, &[]), words: None });
            }
        }
        count += 1;
        at = scriptura_library::collect::next_verse(id);
    }
    Ok(PeekView { label: span_label(from, to), parts, more })
}

#[tauri::command(async)]
pub(crate) fn intro(state: tauri::State<State>, id: String, book: u8, part: String, hl: Option<String>) -> Result<Option<IntroView>, String> {
    let terms = hl_terms(hl.as_deref());
    let lib = lock(&state.lib);
    let store = lib.need(&id)?;
    Ok(store.intro(book, &part).map_err(err)?.map(|i| IntroView {
        source: store.info.title.clone(),
        title: i.title,
        author: i.author,
        blocks: md_blocks(&i.body, &terms),
        range: None,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{make, mapped};

    /// 장절이 기준과 다른 역본: 줄은 기준 장절로 맞추고, 그 역본의 장절과 "앞 절에 함께"를 적는다
    #[test]
    fn chapter_lines_up_by_base_verses() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), "krv", "krv.scriptura");
        mapped(
            dir.path(),
            "odd",
            &[("JHN 1:1", "첫 절"), ("JHN 1:2", "둘과 셋"), ("JHN 1:3", "넷의 앞"), ("JHN 1:4", "넷의 뒤"), ("JHN 2:1", "앞 장의 끝부터")],
            &[("JHN 1:2", "JHN 1:2-3", "걸침"), ("JHN 1:3", "JHN 1:4", "합침"), ("JHN 1:4", "JHN 1:4", "합침"), ("JHN 2:1", "JHN 1:51-2:1", "걸침")],
        );
        let lib = Library::load(&dir.path().join("shelf"));
        // 한 줄: 절 번호와 칸마다 "자료 [장절] 글" 이나 "자료 (함께 든 절)"
        let look = |chapter| -> Vec<String> {
            let v = chapter_view(&lib, 43, chapter, &["krv".into(), "odd".into(), "없음".into()], &[], false).unwrap();
            let cell = |c: &Cell| match &c.with {
                Some(w) => format!("{} ({w})", c.id),
                None => {
                    let parts: Vec<String> = c
                        .parts
                        .iter()
                        .map(|p| format!("[{}] {}", p.label.as_deref().unwrap_or(""), p.runs.iter().map(|r| r.text.as_str()).collect::<String>()))
                        .collect();
                    format!("{} {}", c.id, parts.join(" "))
                }
            };
            v.rows.iter().map(|r| format!("{}: {}", r.verse, r.cells.iter().map(cell).collect::<Vec<_>>().join(" / "))).collect()
        };
        assert_eq!(
            look(1),
            [
                "1: krv [] 태초에 말씀이 계시니라 / odd [] 첫 절",
                "2: odd [] 둘과 셋",
                "3: odd (1:2)",
                "4: odd [1:3] 넷의 앞 [1:4] 넷의 뒤",
                "51: odd [2:1] 앞 장의 끝부터",
            ]
        );
        assert_eq!(look(2), ["1: odd (2:1)"]);
    }
}
