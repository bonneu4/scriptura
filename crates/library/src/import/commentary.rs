//! 기준 절에 붙는 자료의 검증: 주석(문단과 책 글), 참조.

use super::report::{line_no, Bucket};
use super::{json_lines, Contents, Intro, Manifest, Note, Report, XrefGroup};
use crate::markdown::mentions;
use scriptura_core::{parse_usfm, parse_usfm_range, tr};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// 주석: 문단 {"from","to","label","title","body","author"} 또는 책 글 {"book","part","title","body","author"}
pub(super) fn check_notes(data: &str, manifest: &Manifest, rep: &mut Report) -> Contents {
    #[derive(Deserialize)]
    struct Line {
        from: Option<String>,
        to: Option<String>,
        #[serde(default)]
        label: String,
        book: Option<String>,
        part: Option<String>,
        #[serde(default)]
        title: String,
        #[serde(default)]
        body: String,
        #[serde(default)]
        author: String,
    }
    let mut bad_json = Bucket::new(tr!(ko: "JSON 형식 오류(from 이나 book 이 있어야 한다)", en: "JSON format errors (needs from or book)"));
    let mut bad_ref = Bucket::new(tr!(ko: "알 수 없는 성구 표기나 책 코드", en: "Unknown references or book codes"));
    let mut bad_range = Bucket::new(tr!(ko: "범위가 거꾸로이거나 책이 다름", en: "Reversed range or different books"));
    let mut outside = Bucket::new(tr!(ko: "기준 장절에 없는 절", en: "Verses not in the base versification"));
    let mut empty = Bucket::new(tr!(ko: "본문이 빈 문단", en: "Paragraphs with empty text"));
    let mut dup_intro = Bucket::new(tr!(ko: "같은 책의 같은 글이 두 번 나옴", en: "Same book text appears twice"));
    let mut p = Contents::default();
    let mut seen_intro = HashSet::new();
    for (n, line) in json_lines::<Line>(data) {
        let Some(d) = line else {
            bad_json.add(line_no(n));
            continue;
        };
        let author = d.author.trim().to_string();
        if let Some(from) = d.from {
            let to = d.to.unwrap_or_else(|| from.clone());
            let (Some(a), Some(b)) = (parse_usfm(&from), parse_usfm(&to)) else {
                bad_ref.add(format!("{}: {from} ~ {to}", line_no(n)));
                continue;
            };
            if a.book != b.book || b < a {
                bad_range.add(format!("{}: {from} ~ {to}", line_no(n)));
                continue;
            }
            if !a.in_basis() || !b.in_basis() {
                outside.add(format!("{}: {from} ~ {to}", line_no(n)));
            }
            if d.body.trim().is_empty() {
                empty.add(a.usfm());
            }
            p.notes.push(Note { from: a.id(), to: b.id(), label: d.label, title: d.title, body: d.body, author });
        } else if let (Some(code), Some(part)) = (d.book, d.part) {
            let Some(bk) = scriptura_core::find_code(&code) else {
                bad_ref.add(format!("{}: {} '{code}'", line_no(n), tr!(ko: "책", en: "book")));
                continue;
            };
            if !seen_intro.insert((bk.num, part.clone())) {
                dup_intro.add(format!("{}: {code} {part}", line_no(n)));
                continue;
            }
            p.intros.push(Intro { book: bk.num, part, title: d.title, body: d.body, author });
        } else {
            bad_json.add(line_no(n));
        }
    }
    bad_json.flush(&mut rep.errors);
    bad_ref.flush(&mut rep.errors);
    bad_range.flush(&mut rep.errors);
    dup_intro.flush(&mut rep.errors);
    outside.flush(&mut rep.warnings);
    empty.flush(&mut rep.warnings);
    let written: usize = p.notes.iter().map(|x| &x.body).chain(p.intros.iter().map(|x| &x.body)).map(|b| mentions(b).1).sum();
    let books: BTreeSet<u32> = p.notes.iter().map(|x| x.from / 1_000_000).collect();
    let (title, id, nb, nn, ni) = (&manifest.title, &manifest.id, books.len(), p.notes.len(), p.intros.len());
    rep.notes.push(tr!(
        ko: "{title} ({id}): {nb}권 주석 문단 {nn}개, 책 글(서론 등) {ni}개",
        en: "{title} ({id}): {nb} books, {nn} commentary paragraphs, {ni} book texts (introductions and such)"
    ));
    let unnamed = tr!(ko: "(적지 않음)", en: "(not given)");
    let mut by_author: BTreeMap<&str, usize> = BTreeMap::new();
    for x in &p.notes {
        *by_author.entry(if x.author.is_empty() { &unnamed } else { &x.author }).or_default() += 1;
    }
    for (a, c) in by_author {
        rep.notes.push(tr!(ko: "  글쓴이 {a}: 문단 {c}개", en: "  Author {a}: {c} paragraphs"));
    }
    rep.notes.push(tr!(ko: "글 속 성구 표기 {written}개(성구 색인에 넣음)", en: "{written} references written in the text (added to the reference index)"));
    p
}

/// 참조: {"from":"GEN 1:1","label":"beginning","to":["PRO 8:22-24","MRK 13:19"]} 한 줄에 한 묶음
pub(super) fn check_xrefs(data: &str, manifest: &Manifest, rep: &mut Report) -> Contents {
    #[derive(Deserialize)]
    struct Line {
        from: String,
        #[serde(default)]
        label: String,
        to: Vec<String>,
    }
    let mut bad_json = Bucket::new(tr!(ko: "JSON 형식 오류(from, to 가 있어야 한다)", en: "JSON format errors (needs from and to)"));
    let mut bad_ref = Bucket::new(tr!(ko: "알 수 없는 성구 표기", en: "Unknown references"));
    let mut outside = Bucket::new(tr!(ko: "기준 장절에 없는 절(그 참조는 뺀다)", en: "Verses not in the base versification (those references are left out)"));
    let mut p = Contents::default();
    let mut total = 0usize;
    for (n, line) in json_lines::<Line>(data) {
        let Some(d) = line else {
            bad_json.add(line_no(n));
            continue;
        };
        let Some(from) = parse_usfm(&d.from) else {
            bad_ref.add(format!("{}: {}", line_no(n), d.from));
            continue;
        };
        if !from.in_basis() {
            outside.add(format!("{}: {}", line_no(n), d.from));
            continue;
        }
        let mut to = Vec::new();
        for t in &d.to {
            match parse_usfm_range(t) {
                None => bad_ref.add(format!("{}: {t}", line_no(n))),
                Some((a, b)) if !a.in_basis() || !b.in_basis() => outside.add(format!("{}: {t}", line_no(n))),
                Some((a, b)) => to.push((a.id(), b.id())),
            }
        }
        total += to.len();
        if !to.is_empty() {
            p.xrefs.push(XrefGroup { from: from.id(), label: d.label, to });
        }
    }
    bad_json.flush(&mut rep.errors);
    bad_ref.flush(&mut rep.errors);
    outside.flush(&mut rep.warnings);
    let froms: HashSet<u32> = p.xrefs.iter().map(|g| g.from).collect();
    let (title, id, nf, ng) = (&manifest.title, &manifest.id, froms.len(), p.xrefs.len());
    rep.notes.push(tr!(
        ko: "{title} ({id}): 출발 절 {nf}개, 묶음 {ng}개, 참조 {total}개",
        en: "{title} ({id}): {nf} starting verses, {ng} groups, {total} references"
    ));
    p
}
