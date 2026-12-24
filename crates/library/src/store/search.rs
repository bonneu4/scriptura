//! 자료 파일 하나에서 찾기: 절 검색(역본, 원어분석)과 통합 검색(주석, 사전, 문헌, 서재의 책).

use super::{Mention, Store};
use crate::text::{hit_mask, phrase_key, term_key};
use scriptura_core::{Query, Term};
use std::collections::HashSet;

/// 검색 색인 하나의 표 이름: 어절 사전, 어절 → 단위 목록(단위 열 이름), 구 검색용 글이 있는 표(번호 열 이름)
struct Index {
    word: &'static str,
    post: &'static str,
    unit: &'static str,
    text: &'static str,
    id: &'static str,
}

/// 절 단위(역본, 원어분석)
const VERSES: Index = Index { word: "word", post: "posting", unit: "verse", text: "verse", id: "seq" };
/// 글 단위(주석, 사전, 문헌)
const DOCS: Index = Index { word: "dword", post: "dposting", unit: "doc", text: "doc", id: "id" };

/// 통합 검색에서 찾은 글 하나. src = note · intro · entry, item = 그 표의 키
#[derive(Debug, Clone, PartialEq)]
pub struct DocRef {
    pub doc: u32,
    pub src: String,
    pub item: String,
    pub title: String,
}

impl Store {
    /// 낱말 하나에 맞는 단위(절 seq 또는 글 doc)들. 검색 키가 비면 None(그 낱말은 없는 것으로 본다)
    fn term_set(&self, t: &Term, ix: &Index, lo: u32, hi: u32) -> rusqlite::Result<Option<HashSet<u32>>> {
        let Index { word, post, unit, text, id } = ix;
        let seqs = match t {
            Term::Phrase(s) => {
                let k = phrase_key(s);
                if k.is_empty() {
                    return Ok(None);
                }
                match self.phrase_candidates(&k, ix, lo, hi)? {
                    // 좁힐 낱말이 없으면 모든 본문을 훑는다
                    None => self.seqs(&format!("SELECT {id} FROM {text} WHERE instr(plain, ?1) > 0 AND {id} BETWEEN ?2 AND ?3"), &[&k, &lo, &hi])?,
                    Some(cands) => {
                        let mut out = Vec::new();
                        for part in cands.chunks(500) {
                            let marks = vec!["?"; part.len()].join(",");
                            let mut args: Vec<&dyn rusqlite::ToSql> = vec![&k];
                            args.extend(part.iter().map(|s| s as &dyn rusqlite::ToSql));
                            out.extend(self.seqs(&format!("SELECT {id} FROM {text} WHERE instr(plain, ?1) > 0 AND {id} IN ({marks})"), &args)?);
                        }
                        out
                    }
                }
            }
            _ => {
                let k = term_key(t.text());
                if k.is_empty() {
                    return Ok(None);
                }
                let join = format!("SELECT DISTINCT p.{unit} FROM {word} w JOIN {post} p ON p.word = w.id WHERE");
                let range = format!("p.{unit} BETWEEN ?2 AND ?3");
                match t {
                    Term::Prefix(_) => {
                        let upper = format!("{k}\u{10FFFF}");
                        self.seqs(&format!("{join} w.w >= ?1 AND w.w < ?4 AND {range}"), &[&k, &lo, &hi, &upper])?
                    }
                    Term::Contains(_) => self.seqs(&format!("{join} instr(w.w, ?1) > 0 AND {range}"), &[&k, &lo, &hi])?,
                    _ => self.seqs(&format!("{join} w.w = ?1 AND {range}"), &[&k, &lo, &hi])?,
                }
            }
        };
        Ok(Some(seqs.into_iter().collect()))
    }

    /// 검색: 묶음마다 낱말 하나라도 맞고(또는), 모든 묶음이 맞고(그리고), 뺄 낱말이 없는 절의 seq(성경 순서).
    /// books = 찾을 책 범위(포함)
    pub fn search(&self, q: &Query, books: (u8, u8)) -> rusqlite::Result<Vec<u32>> {
        if !self.has_verses() {
            return Ok(Vec::new());
        }
        let lo = books.0 as u32 * 1_000_000;
        let hi = (books.1 as u32 + 1) * 1_000_000 - 1;
        self.run(q, &VERSES, lo, hi)
    }

    /// 통합 검색: 검색 규칙은 절 검색과 같고 단위가 글이다. 보일 순서는 주석 문단(성경 순서), 책 글,
    /// 항목(제목에 검색어가 있는 것 먼저, 그다음 제목 순)이다
    pub fn search_docs(&self, q: &Query) -> rusqlite::Result<Vec<DocRef>> {
        if !self.has_texts() {
            return Ok(Vec::new());
        }
        // 찾은 글(id 차례 = 보일 차례)만 읽는다. 표 전체를 읽으면 큰 자료(브리태니커 10만 글)에서 찾을 때마다 느리다
        let ids = self.run(q, &DOCS, 0, u32::MAX)?;
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let terms = q.terms();
        const CHUNK: usize = 500;
        let mut out = Vec::with_capacity(ids.len());
        for part in ids.chunks(CHUNK) {
            let marks = vec!["?"; part.len()].join(",");
            let args: Vec<&dyn rusqlite::ToSql> = part.iter().map(|s| s as &dyn rusqlite::ToSql).collect();
            let mut st = self.conn.prepare_cached(&format!("SELECT id, src, item, title FROM doc WHERE id IN ({marks}) ORDER BY id"))?;
            let rows = st.query_map(args.as_slice(), |r| Ok(DocRef { doc: r.get(0)?, src: r.get(1)?, item: r.get(2)?, title: r.get(3)? }))?;
            for r in rows {
                out.push(r?);
            }
        }
        let rank = |d: &DocRef| match d.src.as_str() {
            "note" => 0,
            "intro" => 1,
            _ if hit_mask(&d.title.chars().collect::<Vec<_>>(), &terms).contains(&true) => 2,
            _ => 3,
        };
        out.sort_by_cached_key(rank);
        Ok(out)
    }

    /// 찾은 글 하나의 자세한 내용: 언급 꼴(이름, 이어 열 곳)과 본문(마크다운)
    pub fn doc_detail(&self, d: &DocRef) -> rusqlite::Result<Option<(Mention, String)>> {
        Ok(match d.src.as_str() {
            "note" => {
                let Ok(id) = d.item.parse::<i64>() else { return Ok(None) };
                self.note(id)?.map(|n| (Mention::Note { id, from: n.from, to: n.to, label: n.label, title: n.title }, n.body))
            }
            "intro" => {
                let mut st = self.conn.prepare_cached("SELECT book, part, title, body FROM intro WHERE rowid = ?1")?;
                let mut rows = st.query_map([&d.item], |r| {
                    Ok((Mention::Intro { book: r.get(0)?, part: r.get(1)?, title: r.get(2)? }, r.get(3)?))
                })?;
                rows.next().transpose()?
            }
            _ => self.entry(&d.item)?.map(|e| (Mention::Entry { key: e.key, title: e.title }, e.body)),
        })
    }

    /// search 와 같은 규칙. 단위(ix)는 절이나 글
    fn run(&self, q: &Query, ix: &Index, lo: u32, hi: u32) -> rusqlite::Result<Vec<u32>> {
        let mut result: Option<HashSet<u32>> = None;
        for g in &q.groups {
            let mut any: Option<HashSet<u32>> = None;
            for t in g {
                if let Some(set) = self.term_set(t, ix, lo, hi)? {
                    any.get_or_insert_with(HashSet::new).extend(set);
                }
            }
            let Some(set) = any else { continue };
            result = Some(match result {
                None => set,
                Some(prev) => prev.intersection(&set).copied().collect(),
            });
        }
        let mut out: Vec<u32> = result.unwrap_or_default().into_iter().collect();
        if !out.is_empty() {
            for t in &q.not {
                if let Some(set) = self.term_set(t, ix, lo, hi)? {
                    out.retain(|s| !set.contains(s));
                }
            }
        }
        out.sort_unstable();
        Ok(out)
    }

    /// 구 검색의 후보 단위를 낱말 색인으로 좁힌다. 구 "a b c"가 있으면 b 는 어절 키와 같고 c 는 어절 키의 앞부분이다.
    /// 첫 낱말은 어절의 뒷부분일 수 있어 쓰지 않는다. 'i'가 든 낱말도 쓰지 않는다('İ'가 어절 키에서 두 글자가 된다).
    /// 좁힐 낱말이 없으면 None(모두 훑는다)
    fn phrase_candidates(&self, k: &str, ix: &Index, lo: u32, hi: u32) -> rusqlite::Result<Option<Vec<u32>>> {
        let Index { word, post, unit, .. } = ix;
        let parts: Vec<&str> = k.split_whitespace().collect();
        let usable = |t: &str| -> Option<String> {
            let t = t.trim_matches(crate::text::is_punct);
            (!t.is_empty() && !t.contains('i')).then(|| t.to_string())
        };
        let join = format!("SELECT DISTINCT p.{unit} FROM {word} w JOIN {post} p ON p.word = w.id WHERE");
        let range = format!("p.{unit} BETWEEN ?2 AND ?3");
        let mut sets: Vec<Vec<u32>> = Vec::new();
        if parts.len() == 1 {
            if let Some(t) = usable(parts[0]) {
                sets.push(self.seqs(&format!("{join} instr(w.w, ?1) > 0 AND {range}"), &[&t, &lo, &hi])?);
            }
        } else {
            for t in parts[1..parts.len() - 1].iter().filter_map(|t| usable(t)) {
                sets.push(self.seqs(&format!("{join} w.w = ?1 AND {range}"), &[&t, &lo, &hi])?);
            }
            if let Some(t) = usable(parts[parts.len() - 1]) {
                let upper = format!("{t}\u{10FFFF}");
                sets.push(self.seqs(&format!("{join} w.w >= ?1 AND w.w < ?4 AND {range}"), &[&t, &lo, &hi, &upper])?);
            }
        }
        let mut sets = sets.into_iter();
        let Some(first) = sets.next() else { return Ok(None) };
        let mut cand: HashSet<u32> = first.into_iter().collect();
        for s in sets {
            let s: HashSet<u32> = s.into_iter().collect();
            cand.retain(|x| s.contains(x));
        }
        let mut cand: Vec<u32> = cand.into_iter().collect();
        cand.sort_unstable();
        Ok(Some(cand))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::{check, write};
    use crate::testing::{find, psalm_119, sample};
    use crate::{library_dir, Library};
    use scriptura_core::{parse_query, VerseRef};

    /// 색인으로 찾은 절은 모든 본문을 훑어 표시(hit_mask)가 붙는 절과 같다.
    /// 낱말과 부호를 정해진 차례로 섞은 절 수백 개와 검색어 수백 개로 본다
    #[test]
    fn index_finds_what_a_full_scan_marks() {
        const WORDS: [&str; 12] = ["떡", "보리떡", "떡을", "생명의", "생명", "God", "good", "<i>was</i>", "İstanbul", "ΛΌΓΟΣ", "λόγος", "사랑이니라"];
        const MARKS: [&str; 6] = ["", "", ",", ".", "”", "…"];
        // 늘 같은 차례를 주는 섞기(xorshift)
        let mut seed = 0x2026_1219_u32;
        let mut pick = move |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as usize % n
        };
        let mut sentence = |max: usize| -> String {
            let n = 1 + pick(max);
            (0..n).map(|_| format!("{}{}", WORDS[pick(WORDS.len())], MARKS[pick(MARKS.len())])).collect::<Vec<_>>().join(" ")
        };
        let texts: Vec<String> = (0..176).map(|_| sentence(7)).collect();
        let (_d, s) = psalm_119(&texts);

        let mut queries: Vec<String> = Vec::new();
        for w in WORDS.iter().map(|w| w.trim_start_matches("<i>").trim_end_matches("</i>")) {
            queries.extend([w.to_string(), format!("*{w}"), format!("={w}"), format!("\"{w}\"")]);
        }
        for text in &texts {
            // 본문의 아무 데서나 잘라 온 구: 어절 가운데에서 시작하거나 끝나기도 한다
            let plain: Vec<char> = crate::text::parse_markup(text).chars;
            let (a, b) = (plain.len() / 3, plain.len() * 2 / 3 + 1);
            queries.push(format!("\"{}\"", plain[a..b].iter().collect::<String>()));
        }
        for q in &queries {
            let query = parse_query(q);
            let terms = query.terms();
            let scan: Vec<u32> = texts
                .iter()
                .zip(1..)
                .filter(|(t, _)| hit_mask(&crate::text::parse_markup(t).chars, &terms).contains(&true))
                .map(|(_, v)| VerseRef::new(19, 119, v).id())
                .collect();
            assert_eq!(s.search(&query, (1, 66)).unwrap(), scan, "{q}");
        }
    }

    #[test]
    fn 검색_규칙() {
        let (_d, s) = sample();
        assert_eq!(find(&s, "떡"), ["6:35", "6:48"]);
        assert_eq!(find(&s, "*떡"), ["6:9", "6:35", "6:48"]);
        assert_eq!(find(&s, "=떡"), Vec::<String>::new());
        assert_eq!(find(&s, "생명의 떡이니"), ["6:35"]);
        assert_eq!(find(&s, "\"생명의 떡\""), ["6:35", "6:48"]);
        assert_eq!(find(&s, "보리 물고기"), ["6:9"]);
        assert_eq!(find(&s, "shulamite"), ["6:13"]);
        assert_eq!(find(&s, "\"return, o\""), ["6:13"]);
        // 구는 낱말 색인으로 후보를 좁힌 뒤 본문에서 확인한다: 어절 중간에서 시작하거나 끝나는 구도 맞는다
        assert_eq!(find(&s, "\"명의 떡\""), ["6:35", "6:48"]);
        assert_eq!(find(&s, "\"명의 떡이\""), ["6:35", "6:48"]);
        assert_eq!(find(&s, "\"명의 떡이니\""), ["6:35"]);
        assert_eq!(find(&s, "\"생명의\""), ["6:35", "6:48"]);
        assert_eq!(find(&s, "\"명의\""), ["6:35", "6:48"]);
        assert_eq!(find(&s, "\"eturn, o\""), ["6:13"]);
        assert_eq!(find(&s, "\"떡 없는\""), Vec::<String>::new());
        assert_eq!(find(&s, "*"), Vec::<String>::new());
        assert_eq!(s.search(&parse_query("떡"), (1, 42)).unwrap().len(), 0);
        assert_eq!(find(&s, "보리|생명의"), ["6:9", "6:35", "6:48"]);
        assert_eq!(find(&s, "*떡 -보리"), ["6:35", "6:48"]);
        assert_eq!(find(&s, "*떡 -\"생명의 떡이니\""), ["6:9", "6:48"]);
        assert_eq!(find(&s, "생명의 떡이니|떡이로라"), ["6:35", "6:48"]);
        assert_eq!(find(&s, "-보리"), Vec::<String>::new());
        // 없는 낱말과 또는: 있는 쪽만 맞는다
        assert_eq!(find(&s, "없는낱말|보리"), ["6:9"]);
        // 찾은 절들을 한꺼번에 읽기: 하나씩 읽은 것과 같고, 준 차례를 지키며, 없는 절은 빠진다
        let seqs = s.search(&parse_query("*떡"), (1, 66)).unwrap();
        let one: Vec<String> = seqs.iter().map(|&q| s.verse(q).unwrap().unwrap().text).collect();
        let many: Vec<String> = s.verses(&seqs).unwrap().into_iter().map(|r| r.text).collect();
        assert_eq!(many, one);
        let back: Vec<u32> = seqs.iter().rev().copied().chain([1]).collect();
        let rev: Vec<String> = s.verses(&back).unwrap().into_iter().map(|r| r.text).collect();
        assert_eq!(rev, one.into_iter().rev().collect::<Vec<_>>());
    }

    /// 실제 자료 서가에서(손으로 돌린다): 구 검색의 후보 좁히기가 결과를 바꾸지 않는지 모든 본문 훑기와 맞댄다
    ///   cargo test --release -p scriptura-library --lib 구_검색_후보 -- --ignored --nocapture
    #[test]
    #[ignore]
    fn 구_검색_후보_좁히기가_결과를_바꾸지_않는다_실제_자료() {
        let lib = Library::load(&library_dir());
        let phrases = ["하나님의 사랑", "명의 떡", "사랑하사 독생자를", "in the beginning", "the lord", "word was", "조선 시대", "께서 이르시되", "아멘", "eturn, o", "(1) ", "o lord, "];
        let mut checked = 0;
        for s in &lib.stores {
            for ix in [&VERSES, &DOCS] {
                let has = if ix.unit == "verse" { s.has_verses() } else { s.has_texts() };
                if !has {
                    continue;
                }
                for p in phrases {
                    let k = phrase_key(p);
                    let mut fast: Vec<u32> = s.term_set(&Term::Phrase(p.into()), ix, 0, u32::MAX).unwrap().unwrap_or_default().into_iter().collect();
                    fast.sort_unstable();
                    let mut slow = s
                        .seqs(&format!("SELECT {} FROM {} WHERE instr(plain, ?1) > 0", ix.id, ix.text), &[&k])
                        .unwrap();
                    slow.sort_unstable();
                    assert_eq!(fast, slow, "{} {} \"{p}\"", s.info.id, ix.unit);
                    checked += 1;
                }
            }
        }
        println!("맞댄 검색 {checked}번, 모두 같음");
    }

    #[test]
    fn 통합_검색() {
        let d = tempfile::tempdir().unwrap();
        let make = |id: &str, kind: &str, lines: &[&str]| {
            let src = d.path().join(id);
            std::fs::create_dir_all(&src).unwrap();
            std::fs::write(
                src.join("manifest.json"),
                format!(r#"{{"format":"scriptura/1","id":"{id}","kind":"{kind}","title":"{kind}","language":"ko","versification":"기준","source":"시험","license":"시험","made":"2026-12-01"}}"#),
            )
            .unwrap();
            std::fs::write(src.join("data.jsonl"), lines.join("\n")).unwrap();
            let (rep, prep) = check(&src);
            assert!(rep.errors.is_empty(), "{:?}", rep.errors);
            let file = d.path().join(format!("{id}.scriptura"));
            write(&prep.unwrap(), &file, false).unwrap();
            Store::open(&file).unwrap()
        };
        let c = make(
            "c",
            "주석",
            &[
                r#"{"from":"ROM 5:8","to":"ROM 5:8","title":"확증","body":"하나님의 **사랑을** 보이셨다"}"#,
                r#"{"book":"JHN","part":"서론","title":"요한복음 서론","body":"사랑의 복음"}"#,
                r#"{"from":"GEN 1:1","to":"GEN 1:1","title":"태초에","body":"창조와 [사랑](ref:JHN 3:16)"}"#,
                r#"{"from":"GEN 1:2","to":"GEN 1:2","body":"혼돈"}"#,
            ],
        );
        let found = |s: &Store, q: &str| -> Vec<String> {
            s.search_docs(&parse_query(q)).unwrap().into_iter().map(|d| format!("{}:{}", d.src, d.title)).collect()
        };
        // 주석 문단은 성경 순서, 그다음 책 글. 서식과 링크 글자도 찾는다
        assert_eq!(found(&c, "사랑"), ["note:태초에", "note:확증", "intro:요한복음 서론"]);
        assert_eq!(found(&c, "태초"), ["note:태초에"]);
        assert_eq!(found(&c, "사랑 -창조"), ["note:확증", "intro:요한복음 서론"]);
        assert_eq!(found(&c, "\"사랑의 복\""), ["intro:요한복음 서론"]);
        assert_eq!(found(&c, "*랑을"), ["note:확증"]);
        assert!(found(&c, "없는낱말").is_empty());
        let hit = &c.search_docs(&parse_query("혼돈")).unwrap()[0];
        let (m, body) = c.doc_detail(hit).unwrap().unwrap();
        assert!(matches!(m, Mention::Note { from, .. } if from == VerseRef::new(1, 1, 2).id()));
        assert_eq!(body, "혼돈");
        let hit = &c.search_docs(&parse_query("복음")).unwrap()[0];
        assert!(matches!(c.doc_detail(hit).unwrap().unwrap().0, Mention::Intro { book: 43, .. }));

        // 항목: 제목에 검색어가 있는 것 먼저, 그다음 제목 순. 별칭(주제어)도 찾는다
        let y = make(
            "y",
            "문헌",
            &[
                r#"{"id":"y1","title":"가을","body":"기도하는 사람"}"#,
                r#"{"id":"y2","title":"하늘","body":"이야기"}"#,
                r#"{"id":"y3","title":"기도의 힘","body":"이야기"}"#,
                r#"{"id":"y4","title":"나무","aliases":["기도"],"body":"이야기"}"#,
            ],
        );
        assert_eq!(found(&y, "기도"), ["entry:기도의 힘", "entry:가을", "entry:나무"]);
        assert!(matches!(y.doc_detail(&y.search_docs(&parse_query("하늘")).unwrap()[0]).unwrap().unwrap().0,
            Mention::Entry { ref key, .. } if key == "y2"));
        // 절 자료는 통합 검색에 들지 않는다
        let (_d2, bible) = sample();
        assert!(!bible.has_texts());
        assert!(bible.search_docs(&parse_query("떡")).unwrap().is_empty());
    }
}
