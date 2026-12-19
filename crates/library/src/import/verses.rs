//! 절 단위 자료(역본, 원어분석)의 검증: 대응(versification.jsonl)과 본문(data.jsonl).

use super::report::{line_no, Bucket};
use super::{join_words, json_lines, Contents, Manifest, Report, Token, Verse};
use crate::kind::Kind;
use crate::text::is_strong;
use scriptura_core::{parse_usfm, parse_usfm_range, tr, verse_count, VerseRef, BOOKS};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

const MAP_KINDS: [&str; 5] = ["같음", "번호다름", "합침", "일부", "걸침"];

/// 그 자료의 절 ID → 대응하는 기준 절 범위와 대응의 종류
type Mapping = BTreeMap<u32, (VerseRef, VerseRef, String)>;

/// 대응. 파일이 없으면 모든 절의 번호가 기준과 같다
fn read_mapping(dir: &Path, rep: &mut Report) -> Mapping {
    #[derive(Deserialize)]
    struct Line {
        r#ref: String,
        to: String,
        kind: String,
    }
    let mut mapping = Mapping::new();
    let path = dir.join("versification.jsonl");
    if !path.exists() {
        return mapping;
    }
    let data = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            rep.errors.push(tr!(ko: "versification.jsonl 을 읽지 못함: {e}", en: "Couldn't read versification.jsonl: {e}"));
            return mapping;
        }
    };
    for (n, line) in json_lines::<Line>(&data) {
        let l = line_no(n);
        let Some(m) = line else {
            rep.errors.push(tr!(ko: "versification.jsonl {l}: JSON 형식 오류", en: "versification.jsonl {l}: JSON format error"));
            continue;
        };
        let (r, to, k) = (&m.r#ref, &m.to, &m.kind);
        match (parse_usfm(r), parse_usfm_range(to)) {
            (Some(from), Some((a, b))) if MAP_KINDS.contains(&k.as_str()) => {
                if !a.in_basis() || !b.in_basis() {
                    rep.errors.push(tr!(ko: "versification.jsonl {l}: 기준 장절에 없는 대상 '{to}'", en: "versification.jsonl {l}: target not in the base versification '{to}'"));
                } else if mapping.insert(from.id(), (a, b, k.clone())).is_some() {
                    rep.errors.push(tr!(ko: "versification.jsonl {l}: '{r}' 이 두 번 나옴", en: "versification.jsonl {l}: '{r}' appears twice"));
                }
            }
            _ => rep.errors.push(tr!(
                ko: "versification.jsonl {l}: 알 수 없는 표기나 종류 ('{r}' → '{to}', {k})",
                en: "versification.jsonl {l}: unknown reference or kind ('{r}' → '{to}', {k})"
            )),
        }
    }
    mapping
}

#[derive(Deserialize)]
struct DataLine {
    r#ref: String,
    text: Option<String>,
    words: Option<Vec<Token>>,
}

/// 본문을 읽으며 모은 문제들
struct Problems {
    json: Bucket,
    reference: Bucket,
    twice: Bucket,
    order: Bucket,
    empty: Bucket,
    tags: Bucket,
    outside: Bucket,
    no_field: Bucket,
    strong: Bucket,
    only_alt: Bucket,
}

impl Problems {
    fn new(kind: Kind) -> Problems {
        Problems {
            json: Bucket::new(tr!(ko: "JSON 형식 오류", en: "JSON format errors")),
            reference: Bucket::new(tr!(ko: "알 수 없는 성구 표기", en: "Unknown references")),
            twice: Bucket::new(tr!(ko: "같은 성구가 두 번 나옴", en: "Same reference appears twice")),
            order: Bucket::new(tr!(ko: "성경 순서와 다른 줄", en: "Lines out of Bible order")),
            empty: Bucket::new(tr!(ko: "빈 본문", en: "Empty text")),
            tags: Bucket::new(tr!(ko: "쓸 수 없는 서식(<i> 외)이나 닫히지 않은 <i>", en: "Markup other than <i>, or an unclosed <i>")),
            outside: Bucket::new(tr!(ko: "기준 장절에 없는 절(대응표에도 없음)", en: "Verses not in the base versification (and not in the mapping)")),
            no_field: Bucket::new(if kind == Kind::Original {
                tr!(ko: "words 가 없는 줄", en: "Lines without words")
            } else {
                tr!(ko: "text 가 없는 줄", en: "Lines without text")
            }),
            strong: Bucket::new(tr!(ko: "알 수 없는 Strong 번호(H 또는 G + 숫자)", en: "Unknown Strong numbers (H or G + digits)")),
            only_alt: Bucket::new(tr!(ko: "이 본문에는 낱말이 없는 절(다른 본문에만 있음)", en: "Verses with no words in this text (only in another text)")),
        }
    }

    /// 낱말이나 본문의 내용
    fn look(&mut self, r: &VerseRef, text: &str, words: Option<&[Token]>) {
        let Some(words) = words else {
            if text.is_empty() {
                self.empty.add(r.usfm());
            }
            if !markup_ok(text) {
                self.tags.add(r.usfm());
            }
            return;
        };
        if words.is_empty() {
            self.empty.add(r.usfm());
        } else if text.is_empty() {
            self.only_alt.add(r.usfm());
        }
        for s in words.iter().filter_map(|t| t.strong.as_deref()).filter(|s| !is_strong(s)) {
            self.strong.add(format!("{} '{s}'", r.usfm()));
        }
    }
}

pub(super) fn check(dir: &Path, data: &str, kind: Kind, manifest: &Manifest, rep: &mut Report) -> Contents {
    let mut mapping = read_mapping(dir, rep);
    let mut bad = Problems::new(kind);
    let mut verses: Vec<Verse> = Vec::new();
    let mut seen: HashSet<u32> = HashSet::new();
    let mut last = 0u32;
    for (n, line) in json_lines::<DataLine>(data) {
        let Some(d) = line else {
            bad.json.add(line_no(n));
            continue;
        };
        let (text, words) = match (kind, d.text, d.words) {
            (Kind::Original, _, Some(ws)) => (join_words(&ws), Some(ws)),
            (Kind::Version, Some(t), _) => (t.trim().to_string(), None),
            _ => {
                bad.no_field.add(format!("{}: {}", line_no(n), d.r#ref));
                continue;
            }
        };
        let Some(r) = parse_usfm(&d.r#ref) else {
            bad.reference.add(format!("{}: '{}'", line_no(n), d.r#ref));
            continue;
        };
        if !seen.insert(r.id()) {
            bad.twice.add(format!("{}: {}", line_no(n), d.r#ref));
            continue;
        }
        if r.id() < last {
            bad.order.add(format!("{}: {}", line_no(n), d.r#ref));
        }
        last = last.max(r.id());
        bad.look(&r, &text, words.as_deref());
        let (anchor, anchor_to, map) = mapping.remove(&r.id()).unwrap_or_else(|| {
            if !r.in_basis() {
                bad.outside.add(r.usfm());
            }
            (r, r, "같음".to_string())
        });
        verses.push(Verse { r, text, anchor, anchor_to, map, words: words.unwrap_or_default() });
    }
    for r in mapping.keys().filter_map(|id| VerseRef::from_id(*id)) {
        let u = r.usfm();
        rep.warnings.push(tr!(ko: "대응표의 {u} 이 본문에 없음", en: "{u} in the mapping isn't in the text"));
    }
    bad.json.flush(&mut rep.errors);
    bad.reference.flush(&mut rep.errors);
    bad.twice.flush(&mut rep.errors);
    bad.no_field.flush(&mut rep.errors);
    bad.strong.flush(&mut rep.warnings);
    bad.order.flush(&mut rep.warnings);
    bad.empty.flush(&mut rep.warnings);
    bad.tags.flush(&mut rep.warnings);
    bad.outside.flush(&mut rep.warnings);
    missing(&verses).flush(&mut rep.warnings);
    summary(kind, manifest, &verses, rep);
    bad.only_alt.flush(&mut rep.notes);
    Contents { verses, ..Contents::default() }
}

/// 자료에 있는 책들의 기준 절 가운데 이 자료에 없는 절
fn missing(verses: &[Verse]) -> Bucket {
    let covered: HashSet<u32> = verses.iter().flat_map(|v| basis_span(&v.anchor, &v.anchor_to)).collect();
    let books: BTreeSet<u8> = verses.iter().map(|v| v.r.book).collect();
    let mut missing = Bucket::new(tr!(ko: "이 자료에 없는 기준 절", en: "Base verses missing from this data"));
    for b in BOOKS.iter().filter(|b| books.contains(&b.num)) {
        for c in 1..=b.chapters {
            for v in 1..=verse_count(b.num, c).unwrap_or(0) {
                let r = VerseRef::new(b.num, c, v);
                if !covered.contains(&r.id()) {
                    missing.add(r.usfm());
                }
            }
        }
    }
    missing
}

fn summary(kind: Kind, manifest: &Manifest, verses: &[Verse], rep: &mut Report) {
    let mapped = verses.iter().filter(|v| v.map != "같음").count();
    let chapters: BTreeSet<(u8, u16)> = verses.iter().map(|v| (v.r.book, v.r.chapter)).collect();
    let books: BTreeSet<u8> = chapters.iter().map(|(b, _)| *b).collect();
    let (title, id, nb, nc, nv) = (&manifest.title, &manifest.id, books.len(), chapters.len(), verses.len());
    rep.notes.push(tr!(
        ko: "{title} ({id}): {nb}권 {nc}장 {nv}절, 기준 장절과 다른 절 {mapped}",
        en: "{title} ({id}): {nb} books, {nc} chapters, {nv} verses, {mapped} differ from the base versification"
    ));
    if kind == Kind::Original {
        let n: usize = verses.iter().map(|v| v.words.len()).sum();
        rep.notes.push(tr!(ko: "단어 {n}개", en: "{n} words"));
    }
}

/// 기준 장절에서 from 부터 to 까지의 절들(장을 넘을 수 있다)
pub(super) fn basis_span(from: &VerseRef, to: &VerseRef) -> Vec<u32> {
    let mut out = Vec::new();
    let (mut c, mut v) = (from.chapter, from.verse);
    loop {
        let r = VerseRef::new(from.book, c, v);
        if r > *to {
            break;
        }
        out.push(r.id());
        match verse_count(from.book, c) {
            Some(n) if v < n => v += 1,
            Some(_) => {
                c += 1;
                v = 1;
                if verse_count(from.book, c).is_none() {
                    break;
                }
            }
            None => break,
        }
    }
    out
}

/// 서식은 <i>…</i> 만, 짝이 맞아야 한다. 태그처럼 생기지 않은 < (뒤에 영문자나 / 가 오지 않는 것)는
/// 글자다: 「<다윗의 시>」 같은 시편 표제(한글 KJV, 현대어성경). 화면도 <i> 말고는 글자로 그린다(text::parse_markup)
pub(super) fn markup_ok(text: &str) -> bool {
    let mut open = false;
    let mut rest = text;
    while let Some(pos) = rest.find('<') {
        rest = &rest[pos..];
        let tag_like = rest[1..].chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '/');
        if !tag_like {
            rest = &rest[1..];
        } else if let Some(r) = rest.strip_prefix("<i>") {
            if open {
                return false;
            }
            open = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("</i>") {
            if !open {
                return false;
            }
            open = false;
            rest = r;
        } else {
            return false;
        }
    }
    !open
}
