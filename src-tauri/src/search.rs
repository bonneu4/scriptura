//! 검색: 역본 검색, 통합 검색, 단어 연구

use crate::views::{err, mention_item, Hit, MentionItem, SearchView};
use crate::{lock, State};
use scriptura_core::{book, describe, describe_unit, parse_query, Unit};
use scriptura_library::markdown::plain_text;
use scriptura_library::text::{highlight, snippet, Run};
use scriptura_library::{Kind, Library, Store, StrongUse};
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};

/// 역본 하나에서 찾는다. scope = all | ot | nt | b:<책번호>
#[tauri::command(async)]
pub(crate) fn search(state: tauri::State<State>, query: String, id: String, scope: String) -> Result<SearchView, String> {
    let q = parse_query(&query);
    // 찾은 곳 표시는 찾을 낱말로만(뺄 낱말은 표시하지 않는다)
    let terms = q.terms();
    let books = match scope.as_str() {
        "ot" => (1, 39),
        "nt" => (40, 66),
        s => match s.strip_prefix("b:").and_then(|n| n.parse::<u8>().ok()).and_then(book) {
            Some(b) => (b.num, b.num),
            None => (1, 66),
        },
    };
    let lib = lock(&state.lib);
    let store = lib.need(&id)?;
    let seqs = store.search(&q, books).map_err(err)?;
    let mut by_book: BTreeMap<u8, usize> = BTreeMap::new();
    let mut hits = Vec::with_capacity(seqs.len());
    for row in store.verses(&seqs).map_err(err)? {
        *by_book.entry(row.r.book).or_default() += 1;
        hits.push(Hit { anchor: row.anchor, label: row.r.label(), runs: highlight(&row.text, &terms) });
    }
    Ok(SearchView { rule: describe(&q), total: hits.len(), by_book: by_book.into_iter().collect(), hits })
}

// ── 통합 검색: 주석·사전·문헌의 글 ──

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct DocSearchView {
    pub(crate) rule: String,
    /// 모든 자료에서 찾은 글 수
    pub(crate) total: usize,
    pub(crate) groups: Vec<DocGroup>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct DocGroup {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) kind: Kind,
    pub(crate) total: usize,
    pub(crate) hits: Vec<DocHit>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct DocHit {
    /// 여는 곳(이 절을 언급한 글과 같은 꼴)
    pub(crate) item: MentionItem,
    /// 제목(찾은 곳 표시)과 본문 토막
    pub(crate) title: Vec<Run>,
    pub(crate) runs: Vec<Run>,
}

/// 모든 자료를 찾을 때 자료마다 처음 보이는 글 수, 더 보기로 읽는 수, 토막 글자 수
pub(crate) const DOC_FIRST: usize = 10;
pub(crate) const DOC_STEP: usize = 50;
pub(crate) const SNIPPET: usize = 120;

/// 켜진 주석·사전·문헌의 글에서 찾는다. id 가 없으면 모든 자료의 앞 몇 개, 있으면 그 자료의 offset 부터
#[tauri::command(async)]
pub(crate) fn search_docs(state: tauri::State<State>, query: String, id: Option<String>, offset: usize) -> Result<DocSearchView, String> {
    let q = parse_query(&query);
    let terms = q.terms();
    let lib = lock(&state.lib);
    let stores: Vec<&Store> = match &id {
        Some(id) => vec![lib.need(id)?],
        None => lib.active().filter(|s| s.has_texts()).collect(),
    };
    let take = if id.is_some() { DOC_STEP } else { DOC_FIRST };
    let mut view = DocSearchView { rule: describe_unit(&q, Unit::Text), total: 0, groups: Vec::new() };
    for store in stores {
        let found = store.search_docs(&q).map_err(err)?;
        if found.is_empty() {
            continue;
        }
        let mut hits = Vec::new();
        for d in found.iter().skip(offset).take(take) {
            let Some((m, body)) = store.doc_detail(d).map_err(err)? else { continue };
            hits.push(DocHit {
                title: highlight(&d.title, &terms),
                runs: snippet(&plain_text(&body), &terms, SNIPPET),
                item: mention_item(m),
            });
        }
        view.total += found.len();
        view.groups.push(DocGroup {
            id: store.info.id.clone(),
            title: store.info.title.clone(),
            kind: store.info.kind,
            total: found.len(),
            hits,
        });
    }
    Ok(view)
}

// ── 단어 연구: 용례와 번역 분포 ──

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct WordStudy {
    pub(crate) strong: String,
    /// 가장 많이 쓰인 원형
    pub(crate) lemma: Option<String>,
    /// 단어를 찾은 원어분석 자료(이름)
    pub(crate) sources: Vec<String>,
    /// 단어 수, 절 수
    pub(crate) total: usize,
    pub(crate) verses: usize,
    /// 책마다 단어 수
    pub(crate) by_book: Vec<(u8, usize)>,
    /// 원문 형태와 횟수(많은 순)
    pub(crate) forms: Vec<(String, usize)>,
    /// 역본마다 대응 번역어와 횟수(많은 순)
    pub(crate) dist: Vec<Dist>,
    /// book 으로 거른 용례 수와 그중 offset 부터의 한 쪽
    pub(crate) shown: usize,
    pub(crate) uses: Vec<UseLine>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct Dist {
    pub(crate) id: String,
    pub(crate) title: String,
    /// 대응 번역어가 있는 단어 수
    pub(crate) total: usize,
    pub(crate) items: Vec<(String, usize)>,
    /// 목록에 다 싣지 못한 번역어의 종류 수
    pub(crate) rest: usize,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(optional_fields))]
pub(crate) struct UseLine {
    pub(crate) anchor: u32,
    /// 그 자료의 장절(예: "창 1:1")
    pub(crate) label: String,
    pub(crate) w: String,
    /// 이 본문에는 없고 다른 본문에만 있는 단어
    pub(crate) alt_only: bool,
    pub(crate) gloss: BTreeMap<String, String>,
    /// 읽는 역본의 그 절 본문(version 을 주었을 때)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) text: Option<String>,
}

/// 용례 한 쪽에 싣는 수, 분포에 싣는 번역어 수, 형태 수
pub(crate) const USE_STEP: usize = 100;
pub(crate) const DIST_MAX: usize = 30;
pub(crate) const FORM_MAX: usize = 20;

/// 원문 형태 비교용: 끝의 문장부호와 마크프·소프 파숙을 떼고, 헬라어는 소문자로
pub(crate) fn form_key(w: &str) -> String {
    w.trim_end_matches(|c: char| ",.;:·?!׃׀־'’".contains(c) || c.is_whitespace()).to_lowercase()
}

/// 횟수 많은 순(같으면 글자 순)으로 위에서 max 개와 나머지 종류 수
pub(crate) fn top(counts: BTreeMap<String, usize>, max: usize) -> (Vec<(String, usize)>, usize) {
    let mut v: Vec<_> = counts.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let rest = v.len().saturating_sub(max);
    v.truncate(max);
    (v, rest)
}

/// 용례를 거르는 번역어: 역본 ID 와 그 역본의 대응 번역어(꼭 같은 것만)
type GlossPick = (String, String);

/// Strong 번호의 모든 쓰임(켜진 원어분석 자료). book 과 gloss 가 있으면 용례를 그 책, 그 번역어로 거른다(책마다 수는 번역어로만).
/// version 이 있으면 용례마다 그 역본의 절 본문을 붙인다
#[tauri::command(async)]
pub(crate) fn word_study(
    state: tauri::State<State>,
    strong: String,
    book: Option<u8>,
    gloss: Option<GlossPick>,
    version: Option<String>,
    offset: usize,
    all: bool,
) -> Result<WordStudy, String> {
    study(&lock(&state.lib), &StudyReq { strong, book, gloss, version, offset, all })
}

struct StudyReq {
    strong: String,
    book: Option<u8>,
    gloss: Option<GlossPick>,
    version: Option<String>,
    /// 용례의 몇째부터. all 이면 남은 것 모두
    offset: usize,
    all: bool,
}

impl StudyReq {
    fn gloss_ok(&self, u: &StrongUse) -> bool {
        self.gloss.as_ref().is_none_or(|(id, g)| u.gloss.get(id).is_some_and(|x| x.trim() == g))
    }

    fn book_ok(&self, u: &StrongUse) -> bool {
        self.book.is_none_or(|b| book_of(u) == b)
    }
}

fn book_of(u: &StrongUse) -> u8 {
    (u.seq / 1_000_000) as u8
}

/// 이 본문의 낱말. 다른 본문에만 있는 단어면 그 표기
fn shown_word(u: &StrongUse) -> &str {
    if u.w.is_empty() { u.alt.as_deref().unwrap_or("") } else { &u.w }
}

fn study(lib: &Library, req: &StudyReq) -> Result<WordStudy, String> {
    let reading = req.version.as_deref().map(|id| lib.need(id)).transpose()?;
    let mut all: Vec<(&Store, StrongUse)> = Vec::new();
    let mut sources = Vec::new();
    for store in lib.active().filter(|s| s.has_tokens()) {
        let uses = store.strong_uses(&req.strong).map_err(err)?;
        if !uses.is_empty() {
            sources.push(store.info.title.clone());
        }
        all.extend(uses.into_iter().map(|u| (store, u)));
    }
    let mut lemmas: BTreeMap<String, usize> = BTreeMap::new();
    let mut forms: BTreeMap<String, usize> = BTreeMap::new();
    let mut by_book: BTreeMap<u8, usize> = BTreeMap::new();
    let mut verses = HashSet::new();
    for (store, u) in &all {
        if let Some(l) = u.lemma.as_deref().filter(|l| !l.is_empty()) {
            *lemmas.entry(l.to_string()).or_default() += 1;
        }
        let w = shown_word(u);
        if !w.is_empty() {
            *forms.entry(form_key(w)).or_default() += 1;
        }
        if req.gloss_ok(u) {
            *by_book.entry(book_of(u)).or_default() += 1;
        }
        verses.insert((store.info.id.as_str(), u.seq));
    }
    let picked: Vec<_> = all.iter().filter(|(_, u)| req.gloss_ok(u) && req.book_ok(u)).collect();
    let page = if req.all { usize::MAX } else { USE_STEP };
    let mut uses = Vec::new();
    for (store, u) in picked.iter().skip(req.offset).take(page) {
        uses.extend(use_line(store, u, reading)?);
    }
    Ok(WordStudy {
        strong: req.strong.clone(),
        lemma: top(lemmas, 1).0.into_iter().next().map(|(l, _)| l),
        sources,
        total: all.len(),
        verses: verses.len(),
        by_book: by_book.into_iter().collect(),
        forms: top(forms, FORM_MAX).0,
        dist: distribution(lib, all.iter().map(|(_, u)| u)),
        shown: picked.len(),
        uses,
    })
}

/// 역본마다 대응 번역어의 분포. 차례는 자료 서가 순서(한국어 먼저)
fn distribution<'a>(lib: &Library, uses: impl Iterator<Item = &'a StrongUse>) -> Vec<Dist> {
    let mut glosses: BTreeMap<&str, BTreeMap<String, usize>> = BTreeMap::new();
    for (id, g) in uses.flat_map(|u| &u.gloss) {
        let g = g.trim();
        if !g.is_empty() {
            *glosses.entry(id).or_default().entry(g.to_string()).or_default() += 1;
        }
    }
    let rank = |id: &str| lib.stores.iter().position(|s| s.info.id == id).unwrap_or(usize::MAX);
    let mut dist: Vec<Dist> = glosses
        .into_iter()
        .map(|(id, counts)| {
            let total = counts.values().sum();
            let (items, rest) = top(counts, DIST_MAX);
            let title = lib.get(id).map(|s| s.info.title.clone()).unwrap_or_else(|| id.to_uppercase());
            Dist { id: id.to_string(), title, total, items, rest }
        })
        .collect();
    dist.sort_by_key(|d| rank(&d.id));
    dist
}

/// 용례 한 줄. reading 이 있으면 그 역본의 절 본문을 붙인다
fn use_line(store: &Store, u: &StrongUse, reading: Option<&Store>) -> Result<Option<UseLine>, String> {
    let Some(row) = store.verse(u.seq).map_err(err)? else { return Ok(None) };
    let text = match reading {
        Some(s) => Some(s.at_anchor(row.anchor).map_err(err)?.into_iter().map(|r| r.text).collect::<Vec<_>>().join(" ")),
        None => None,
    };
    Ok(Some(UseLine {
        text,
        anchor: row.anchor,
        label: row.r.label(),
        w: shown_word(u).to_string(),
        alt_only: u.w.is_empty(),
        gloss: u.gloss.clone(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{add, make};

    /// 용례를 번역어와 책으로 거르고, 읽는 역본의 절 본문을 붙인다
    #[test]
    fn word_study_filters_by_gloss() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        make(d, "krv", "krv.scriptura");
        add(
            d,
            "gnt.scriptura",
            r#"{"format":"scriptura/1","id":"gnt","kind":"원어분석","title":"원문","language":"grc","versification":"기준","source":"시험","license":"시험","made":"2026-12-17"}"#,
            &[
                r#"{"ref":"JHN 1:1","words":[{"w":"λόγος","strong":"G3056","gloss":{"krv":"말씀이"}},{"w":"λόγος","strong":"G3056","gloss":{"krv":"말씀은"}}]}"#,
                r#"{"ref":"1JN 1:1","words":[{"w":"λόγου","strong":"G3056","gloss":{"krv":"말씀이"}}]}"#,
            ],
        );
        let lib = Library::load(&d.join("shelf"));
        let run = |book, gloss: Option<&str>| {
            let gloss = gloss.map(|g| ("krv".into(), g.into()));
            study(&lib, &StudyReq { strong: "G3056".into(), book, gloss, version: Some("krv".into()), offset: 0, all: false }).unwrap()
        };
        let all = run(None, None);
        assert_eq!((all.total, all.shown, all.by_book.as_slice()), (3, 3, [(43, 2), (62, 1)].as_slice()));
        assert_eq!(all.uses[0].text.as_deref(), Some("태초에 말씀이 계시니라"));
        // 거르면 보이는 수와 책마다 수만 바뀌고, 단어 전체의 수와 분포는 그대로
        let some = run(None, Some("말씀이"));
        assert_eq!((some.total, some.shown, some.by_book.as_slice()), (3, 2, [(43, 1), (62, 1)].as_slice()));
        assert_eq!(some.dist[0].total, 3);
        assert_eq!(run(Some(62), Some("말씀이")).shown, 1);
        assert_eq!(run(None, Some("말씀")).shown, 0);
    }
}
