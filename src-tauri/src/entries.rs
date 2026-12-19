//! 사전·문헌·서재의 책 항목: 찾기, 항목 하나, 목록, 묶음, 그림

use crate::text::hl_terms;
use crate::views::{book_blocks, err, md_blocks};
use crate::{lock, State};
use scriptura_core::{tr, Term};
use scriptura_library::markdown::Block;
use scriptura_library::reader::Near;
use scriptura_library::{EntryLine, Kind, Store};
use serde::Serialize;

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct EntryView {
    /// 자료 ID 와 이름
    pub(crate) id: String,
    pub(crate) source: String,
    pub(crate) key: String,
    pub(crate) title: String,
    /// 문헌의 묶음(사전은 빈 글)
    pub(crate) group: String,
    pub(crate) aliases: Vec<String>,
    pub(crate) blocks: Vec<Block>,
}

pub(crate) fn entry_view(store: &Store, key: &str, terms: &[Term]) -> Result<Option<EntryView>, String> {
    let Some(e) = store.entry(key).map_err(err)? else { return Ok(None) };
    let bs = if store.is_book() { book_blocks(&e.body, terms) } else { md_blocks(&e.body, terms) };
    Ok(Some(EntryView {
        id: store.info.id.clone(),
        source: store.info.title.clone(),
        key: e.key,
        title: e.title,
        group: e.group,
        aliases: e.aliases,
        blocks: bs,
    }))
}

/// 키(Strong 번호 등)가 맞는 항목을 모든 사전에서 찾는다
#[tauri::command(async)]
pub(crate) fn lookup(state: tauri::State<State>, key: String) -> Result<Vec<EntryView>, String> {
    let lib = lock(&state.lib);
    let mut out = Vec::new();
    for store in lib.active().filter(|s| s.info.kind == Kind::Dictionary) {
        // 세분 번호(H1254A)가 그 자료에 없으면 기본 번호(H1254)로 한 번 더 찾는다
        let v = match entry_view(store, &key, &[])? {
            Some(v) => Some(v),
            None => match scriptura_library::text::strong_base(&key) {
                Some(base) => entry_view(store, base, &[])?,
                None => None,
            },
        };
        out.extend(v);
    }
    Ok(out)
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct StrongLine {
    pub(crate) key: String,
    pub(crate) word: String,
    pub(crate) gloss: String,
}

/// 입력 칸의 후보로 보이는 원어 낱말 수
const MEANING_MAX: usize = 5;

/// 켜진 사전에서 한 줄 뜻이 query 로 시작하는 원어 낱말 몇 개
#[tauri::command(async)]
pub(crate) fn strong_find(state: tauri::State<State>, query: String) -> Result<Vec<StrongLine>, String> {
    let lib = lock(&state.lib);
    let mut out: Vec<StrongLine> = Vec::new();
    for store in lib.active() {
        for (key, word, gloss) in store.strong_by_meaning(&query, MEANING_MAX).map_err(err)? {
            if !out.iter().any(|x| x.key == key) {
                out.push(StrongLine { key, word, gloss });
            }
        }
    }
    out.truncate(MEANING_MAX);
    Ok(out)
}

#[tauri::command(async)]
pub(crate) fn entry(state: tauri::State<State>, id: String, key: String, hl: Option<String>) -> Result<Option<EntryView>, String> {
    let terms = hl_terms(hl.as_deref());
    let lib = lock(&state.lib);
    let store = lib.need(&id)?;
    entry_view(store, &key, &terms)
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct EntryList {
    pub(crate) total: usize,
    pub(crate) items: Vec<EntryLine>,
}

pub(crate) const LIST_STEP: usize = 100;

// ── 서재: 자료를 책처럼 읽는다(사전·문헌·책·주석). 차례는 scriptura_library::reader ──

/// 서재 목차: 묶음 하나(빈 글이면 모두)의 항목들
#[tauri::command(async)]
pub(crate) fn toc(state: tauri::State<State>, id: String, query: String, group: String, offset: usize) -> Result<EntryList, String> {
    let lib = lock(&state.lib);
    let store = lib.need(&id)?;
    let (total, items) = store.toc(&query, &group, offset, LIST_STEP).map_err(err)?;
    Ok(EntryList { total, items })
}

/// 서재 목차의 묶음과 항목 수(차례대로)
#[tauri::command(async)]
pub(crate) fn toc_groups(state: tauri::State<State>, id: String) -> Result<Vec<(String, usize)>, String> {
    let lib = lock(&state.lib);
    let store = lib.need(&id)?;
    store.toc_groups().map_err(err)
}

/// 열람실에서 읽는 항목 하나와 그 자리(앞 편·다음 편)
#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct ReadView {
    pub(crate) entry: EntryView,
    pub(crate) near: Option<Near>,
}

#[tauri::command(async)]
pub(crate) fn toc_read(state: tauri::State<State>, id: String, key: String) -> Result<Option<ReadView>, String> {
    let lib = lock(&state.lib);
    let store = lib.need(&id)?;
    let entry = if store.info.kind == Kind::Commentary {
        let Some(p) = store.note_piece(&key).map_err(err)? else { return Ok(None) };
        let (title, group) = store.note_piece_title(&p);
        let body = p.into_body();
        EntryView { id: store.info.id.clone(), source: store.info.title.clone(), key: key.clone(), title, group, aliases: Vec::new(), blocks: md_blocks(&body, &[]) }
    } else {
        let Some(e) = entry_view(store, &key, &[])? else { return Ok(None) };
        e
    };
    let near = store.toc_near(&key).map_err(err)?;
    Ok(Some(ReadView { entry, near }))
}

#[tauri::command(async)]
pub(crate) fn media(state: tauri::State<State>, id: String, name: String) -> Result<tauri::ipc::Response, String> {
    let lib = lock(&state.lib);
    let store = lib.need(&id)?;
    let (_, data) = store.media(&name).map_err(err)?.ok_or_else(|| tr!(ko: "그림 {name} 이 자료에 없어요.", en: "The image {name} isn't in the data."))?;
    Ok(tauri::ipc::Response::new(data))
}
