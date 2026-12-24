//! 화면에 넘기는 모양들과 여러 명령이 함께 쓰는 작은 도움 함수

use scriptura_core::{parse_usfm_range, tr, Passage, Term};
use scriptura_library::markdown::{blocks, link_cites, mark_hits, Block, Span};
use scriptura_library::text::Run;
use scriptura_library::{Info, Mention, Token};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Resolved {
    Passage { passage: Passage, full_label: String },
    Search { query: String },
    Invalid { message: String },
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct LibraryView {
    pub(crate) dir: String,
    pub(crate) items: Vec<ShelfItem>,
    pub(crate) problems: Vec<String>,
    /// 서재에서 차례를 정한 적이 있다(서재 설정의 arranged)
    pub(crate) arranged: bool,
    /// 사용자가 고른 선반 표지 색(선반 이름 → 색 이름). 고르지 않은 선반은 없다
    pub(crate) hue: BTreeMap<String, String>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct ShelfItem {
    #[serde(flatten)]
    pub(crate) info: Info,
    pub(crate) on: bool,
    /// 사용자가 옮긴 선반 이름(옮기지 않았으면 빈 글)
    pub(crate) shelf: String,
}

/// 본문 한 칸의 한 조각. label 은 그 역본의 장절이 기준과 다르거나 한 칸에 여러 절이 있을 때만 붙는다.
#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct Part {
    pub(crate) label: Option<String>,
    pub(crate) runs: Vec<Run>,
    /// 원어분석 자료의 단어들(요청했을 때만)
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub(crate) words: Option<Vec<Token>>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct Cell {
    pub(crate) id: String,
    pub(crate) parts: Vec<Part>,
    /// 이 역본에서는 앞 절에 함께 들어 있다(그 절 표기)
    pub(crate) with: Option<String>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct VerseRow {
    pub(crate) verse: u16,
    pub(crate) cells: Vec<Cell>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct ChapterView {
    pub(crate) rows: Vec<VerseRow>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct Hit {
    pub(crate) anchor: u32,
    pub(crate) label: String,
    pub(crate) runs: Vec<Run>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct SearchView {
    pub(crate) rule: String,
    pub(crate) total: usize,
    pub(crate) by_book: Vec<(u8, usize)>,
    pub(crate) hits: Vec<Hit>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct VerseVersion {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) parts: Vec<Part>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct VerseView {
    pub(crate) label: String,
    pub(crate) versions: Vec<VerseVersion>,
    /// 원어분석(parts 마다 words 가 있다)
    pub(crate) original: Vec<VerseVersion>,
    pub(crate) notes: Vec<NoteGroup>,
    pub(crate) xrefs: Vec<XrefView>,
    /// 이 절을 언급한 글: 자료(주석, 사전, 문헌)마다
    pub(crate) mentions: Vec<MentionGroup>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct MentionGroup {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) items: Vec<MentionItem>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum MentionItem {
    Note { note: i64, label: String, title: String },
    Intro { book: u8, part: String, title: String },
    Entry { key: String, title: String },
    /// 글에서 이 절을 적은 내 노트(target 은 노트 대상)
    UserNote { target: String, label: String, preview: String },
}

pub(crate) fn mention_item(m: Mention) -> MentionItem {
    match m {
        Mention::Note { id, from, to, label, title } => {
            MentionItem::Note { note: id, label: note_place(from, to, &label), title }
        }
        Mention::Intro { book, part, title } => MentionItem::Intro { book, part, title },
        Mention::Entry { key, title } => MentionItem::Entry { key, title },
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct XrefView {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) groups: Vec<XrefGroupView>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct XrefGroupView {
    pub(crate) label: String,
    pub(crate) refs: Vec<XrefRef>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct XrefRef {
    pub(crate) from: u32,
    pub(crate) to: u32,
    /// 예: "잠 8:22-24", "수 14:1-21:45"
    pub(crate) label: String,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct PeekView {
    pub(crate) label: String,
    pub(crate) parts: Vec<Part>,
    pub(crate) more: bool,
}

pub(crate) const PEEK_MAX: usize = 3;

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct NoteGroup {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) items: Vec<NoteItem>,
    /// 이 책에 붙은 글(서론, 연구 …)의 이름들
    pub(crate) intros: Vec<IntroName>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct NoteItem {
    /// 주석 자료 안의 문단 번호(모음에 담을 때)
    pub(crate) id: i64,
    /// 범위 표기(예: "1:2~3")
    pub(crate) label: String,
    pub(crate) title: String,
    pub(crate) author: String,
    pub(crate) blocks: Vec<Block>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct IntroName {
    pub(crate) part: String,
    pub(crate) title: String,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(optional_fields))]
pub(crate) struct IntroView {
    pub(crate) source: String,
    pub(crate) title: String,
    pub(crate) author: String,
    pub(crate) blocks: Vec<Block>,
    /// 주석 문단이 다루는 기준 절 범위(책 글에는 없다)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) range: Option<(u32, u32)>,
}

/// 마크다운 본문 → 덩어리(글 속 성구 표기를 링크로, 성구 링크 정리, 검색어에 맞는 곳 표시)
pub(crate) fn md_blocks(md: &str, terms: &[Term]) -> Vec<Block> {
    blocks_of(md, terms, true)
}

/// 서재의 책 본문 → 덩어리. 성경과 잇지 않으므로 글 속 성구 표기를 링크로 만들지 않는다
pub(crate) fn book_blocks(md: &str, terms: &[Term]) -> Vec<Block> {
    blocks_of(md, terms, false)
}

fn blocks_of(md: &str, terms: &[Term], cites: bool) -> Vec<Block> {
    let mut bs = blocks(md);
    if cites {
        link_cites(&mut bs);
    }
    mark_hits(&mut bs, terms);
    for b in &mut bs {
        b.spans_mut().iter_mut().for_each(if cites { fix_link } else { drop_ref });
    }
    bs
}

/// 주석 문단의 범위 표기(서재 목차와 같은 함수를 쓴다)
pub(crate) use scriptura_library::reader::{note_head, note_label, note_place};

/// 명령이 화면에 돌려줄 오류. 원래 글은 기록(logs/scriptura.log)에 남기고, 화면에는 화면 언어로 준다:
/// SQLite 오류는 종류에 맞는 글, 앱이 만든 글(String, 이미 화면 언어)은 그대로,
/// 파일 오류는 앞에 설명을 붙여 운영체제의 글을 함께, 나머지는 「처리하지 못했어요」
pub(crate) fn err<E: std::fmt::Display + 'static>(e: E) -> String {
    let raw = e.to_string();
    crate::log::write("오류", &raw);
    let any = &e as &dyn std::any::Any;
    if let Some(db) = any.downcast_ref::<scriptura_library::rusqlite::Error>() {
        return scriptura_library::db_message(db);
    }
    if any.is::<String>() {
        return raw;
    }
    if any.is::<std::io::Error>() {
        return tr!(ko: "파일을 다루지 못했어요: {raw}", en: "Couldn't work with the file: {raw}");
    }
    tr!(ko: "처리하지 못했어요. 자세한 내용은 기록(logs)에 남겼어요.", en: "Something went wrong. Details are in the log (logs).")
}

pub(crate) fn no_folder(dir: &Path, e: std::io::Error) -> String {
    let d = dir.display();
    tr!(ko: "{d}: 폴더를 만들지 못했어요 ({e})", en: "{d}: couldn't create the folder ({e})")
}

pub(crate) fn no_write(file: &Path, e: std::io::Error) -> String {
    let f = file.display();
    tr!(ko: "{f}: 쓰지 못했어요 ({e})", en: "{f}: couldn't write ({e})")
}

pub(crate) fn bad_verse() -> String {
    tr!(ko: "잘못된 절", en: "Invalid verse")
}

/// 성구 링크를 떼고 글자만 남긴다(서재의 책은 성경과 잇지 않는다)
fn drop_ref(span: &mut Span) {
    if span.link.as_deref().is_some_and(|l| l.starts_with("ref:")) {
        span.link = None;
    }
}

/// 성구 링크를 "ref:<기준 절 ID>-<기준 절 ID>"로 바꾼다. 기준 장절에 없으면 링크를 뗀다
pub(crate) fn fix_link(span: &mut Span) {
    let Some(r) = span.link.as_deref().and_then(|l| l.strip_prefix("ref:")) else { return };
    span.link = match parse_usfm_range(r) {
        Some((a, b)) if a.in_basis() && b.in_basis() => Some(format!("ref:{}-{}", a.id(), b.id())),
        _ => None,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn links(blocks: &[Block]) -> Vec<&str> {
        blocks.iter().flat_map(Block::spans).filter_map(|s| s.link.as_deref()).collect()
    }

    /// 성구 링크는 기준 절 ID 로, 기준에 없는 절은 글자만. 서재의 책은 성경과 잇지 않고 항목 링크만 남긴다
    #[test]
    fn links_point_to_base_verses() {
        let md = "롬 5:8 [범위](ref:JHN 3:16-18) [없음](ref:JHN 99:1) [항목](item:dic/a)";
        assert_eq!(links(&md_blocks(md, &[])), ["ref:45005008-45005008", "ref:43003016-43003018", "item:dic/a"]);
        assert_eq!(links(&book_blocks(md, &[])), ["item:dic/a"]);
    }
}
