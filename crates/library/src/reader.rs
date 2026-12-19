//! 서재에서 읽기: 사전·문헌·서재의 책·주석을 책처럼 차례대로 읽는다(목차, 앞 편·다음 편, 몇째 편인지).
//!
//! 차례는 자료에 적힌 것으로만 정한다.
//! - 서재의 책: 책에 적힌 차례(ord)
//! - 문헌: 묶음 → 제목 (항목 목록과 같은 차례)
//! - 사전: 제목 (항목 목록과 같은 차례)
//! - 주석: 성경 책 차례 → 그 책의 책 글(서론 먼저) → 문단(앞 절부터, 같으면 원고 차례)
//!
//! 주석의 항목 키: 책 글은 "i<책 번호>/<part>", 문단은 "n<문단 id>". 묶음 이름은 성경 책 이름이다.

use crate::import::{Intro, Note};
use crate::kind::Kind;
use crate::markdown::preview;
use crate::store::{EntryLine, Store, PREVIEW};
use rusqlite::OptionalExtension;
use scriptura_core::{VerseRef, BOOKS};
use serde::Serialize;

/// 읽는 곳의 자리와 앞뒤 항목
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct Near {
    /// 몇째 항목인가(1부터)
    pub pos: usize,
    /// 그 묶음 안에서 몇째인가(1부터. 묶음이 없으면 pos 와 같다). 목차를 그 자리부터 펼칠 때 쓴다
    pub in_group: usize,
    pub total: usize,
    pub prev: Option<EntryLine>,
    pub next: Option<EntryLine>,
}

#[derive(Debug, Clone)]
pub enum NotePiece {
    Intro(Intro),
    Note(Note),
}

impl NotePiece {
    pub fn into_body(self) -> String {
        match self {
            NotePiece::Intro(i) => i.body,
            NotePiece::Note(n) => n.body,
        }
    }
}

/// 범위 표기: "장:절", "장:절~절", "장:절~장:절"
pub fn range_label(from: u32, to: u32) -> String {
    match (VerseRef::from_id(from), VerseRef::from_id(to)) {
        (Some(a), Some(b)) if a == b => a.cv(),
        (Some(a), Some(b)) if a.chapter == b.chapter => format!("{}~{}", a.cv(), b.verse),
        (Some(a), Some(b)) => format!("{}~{}", a.cv(), b.cv()),
        _ => String::new(),
    }
}

/// 주석 문단의 범위 표기: 원고의 표기가 있으면 그것, 없으면 "장:절~절"
pub fn note_label(n: &Note) -> String {
    if n.label.is_empty() { range_label(n.from, n.to) } else { n.label.clone() }
}

/// 주석 문단의 자리: "롬 5:8"(원고의 범위 표기가 있으면 그것)
pub fn note_place(from: u32, to: u32, label: &str) -> String {
    let book = VerseRef::from_id(from).map(|r| BOOKS[r.book as usize - 1].abbr()).unwrap_or_default();
    let range = if label.is_empty() { range_label(from, to) } else { label.to_string() };
    format!("{book} {range}")
}

/// 주석 문단의 온 이름: "롬 5:8 · 확증"(제목이 없으면 "롬 5:8")
pub fn note_head(n: &Note) -> String {
    let head = note_place(n.from, n.to, &n.label);
    if n.title.is_empty() { head } else { format!("{head} · {}", n.title) }
}

/// 주석 목차의 문단 제목: "5:3 심령이 가난한 자", 제목이 없으면 범위 표기만
fn note_title(n: &Note) -> String {
    let l = note_label(n);
    if n.title.is_empty() { l } else { format!("{l} {}", n.title) }
}

fn book_name(b: i64) -> String {
    usize::try_from(b).ok().and_then(|i| BOOKS.get(i.wrapping_sub(1))).map(|x| x.name().to_string()).unwrap_or_default()
}
fn book_num(name: &str) -> Option<u8> {
    BOOKS.iter().find(|b| b.ko_name == name || b.en_name == name).map(|b| b.num)
}

/// 주석의 항목 전부를 차례 열(a, b, c, d)과 함께 내는 SQL. 책 글: (책, 0, 서론 먼저, part), 문단: (책, 1, 첫 절, id)
const NOTE_ITEMS: &str = "
    SELECT 'i' || book || '/' || part AS key, book AS a, 0 AS b, CASE part WHEN '서론' THEN 0 ELSE 1 END AS c, part AS d,
           title, 0 AS f, 0 AS t, '' AS l
      FROM intro
    UNION ALL
    SELECT 'n' || id, from_id / 1000000, 1, from_id, id, title, from_id, to_id, label
      FROM note";

impl Store {
    pub(crate) fn count_items(&self) -> rusqlite::Result<usize> {
        let sql = if self.has_entries() {
            "SELECT count(*) FROM entry"
        } else if self.info.kind == Kind::Commentary {
            "SELECT (SELECT count(*) FROM note) + (SELECT count(*) FROM intro)"
        } else {
            return Ok(0);
        };
        self.conn.query_row(sql, [], |r| r.get::<_, i64>(0)).map(|n| n as usize)
    }

    /// 차례의 SQL(열: key, title, grp, a, b, c, d — 차례는 (a, b, c, d))
    fn toc_source(&self) -> Option<String> {
        Some(match self.info.kind {
            Kind::Literature => "SELECT key, title, grp, grp AS a, title AS b, length(key) AS c, key AS d FROM entry".into(),
            Kind::Dictionary => "SELECT key, title, '' AS grp, title AS a, length(key) AS b, key AS c, 0 AS d FROM entry".into(),
            Kind::Commentary => format!("SELECT key, title, CAST(a AS TEXT) AS grp, a, b, c, d FROM ({NOTE_ITEMS})"),
            Kind::Version | Kind::Original | Kind::Reference | Kind::Book => return None,
        })
    }

    /// 목차의 묶음과 항목 수(차례대로). 사전은 묶음이 없다
    pub fn toc_groups(&self) -> rusqlite::Result<Vec<(String, usize)>> {
        if self.info.kind != Kind::Commentary {
            return self.entry_groups();
        }
        let mut st = self.conn.prepare_cached(&format!("SELECT a, count(*) FROM ({NOTE_ITEMS}) GROUP BY a ORDER BY a"))?;
        let rows = st.query_map([], |r| Ok((book_name(r.get(0)?), r.get::<_, i64>(1)? as usize)))?;
        rows.collect()
    }

    /// 목차: 묶음 하나(빈 글이면 모두)에서 `query` 가 이름에 든 항목들. 돌려주는 값 = (맞는 항목 수, offset 부터 limit 개)
    pub fn toc(&self, query: &str, group: &str, offset: usize, limit: usize) -> rusqlite::Result<(usize, Vec<EntryLine>)> {
        if self.info.kind != Kind::Commentary {
            return self.entry_list(query, group, offset, limit);
        }
        let book: i64 = if group.is_empty() { 0 } else { book_num(group).map_or(-1, i64::from) };
        let q = query.trim().to_lowercase();
        // 문단은 목차에 보이는 이름(범위 표기 + 제목)으로 찾는다. 범위 표기는 원고에 없으면 지어 붙이므로 이름을 다 지은 뒤 거른다
        let mut st = self.conn.prepare_cached(&format!(
            "SELECT key, a, title, f, t, l FROM ({NOTE_ITEMS}) WHERE ?1 = 0 OR a = ?1 ORDER BY a, b, c, d"
        ))?;
        let all = st.query_map([book], |r| {
            let key: String = r.get(0)?;
            let title: String = r.get(2)?;
            let title = if key.starts_with('n') {
                note_title(&Note { from: r.get(3)?, to: r.get(4)?, label: r.get(5)?, title, body: String::new(), author: String::new() })
            } else {
                title
            };
            Ok(EntryLine { key, title, group: book_name(r.get(1)?), preview: String::new() })
        })?;
        let mut hits = Vec::new();
        for line in all {
            let line = line?;
            if q.is_empty() || line.title.to_lowercase().contains(&q) {
                hits.push(line);
            }
        }
        let total = hits.len();
        let mut page: Vec<EntryLine> = hits.into_iter().skip(offset).take(limit).collect();
        if !q.is_empty() {
            for line in &mut page {
                let body = self.note_piece(&line.key)?.map(NotePiece::into_body).unwrap_or_default();
                line.preview = preview(&body, PREVIEW);
            }
        }
        Ok((total, page))
    }

    /// 서재의 책: 차례 색인(entry_ord)으로 바로 찾는다(10만 항목 책에서도 빠르게)
    fn book_near(&self, key: &str) -> rusqlite::Result<Option<Near>> {
        let cur: Option<(i64, String)> = self
            .conn
            .prepare_cached("SELECT ord, grp FROM entry WHERE key = ?1")?
            .query_row([key], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        let Some((ord, grp)) = cur else { return Ok(None) };
        let side = |sql: &str| -> rusqlite::Result<Option<EntryLine>> {
            let mut st = self.conn.prepare_cached(sql)?;
            let mut rows = st.query_map([ord], |r| Ok(EntryLine { key: r.get(0)?, title: r.get(1)?, group: r.get(2)?, preview: String::new() }))?;
            rows.next().transpose()
        };
        let pos = self.conn.prepare_cached("SELECT count(*) FROM entry WHERE ord <= ?1")?.query_row([ord], |r| r.get::<_, i64>(0))? as usize;
        // 묶음 없는 항목은 목차의 「전체」 탭에서 보이므로 책 전체에서의 자리
        let in_group = if grp.is_empty() {
            pos
        } else {
            self.conn
                .prepare_cached("SELECT count(*) FROM entry WHERE grp = ?1 AND ord <= ?2")?
                .query_row(rusqlite::params![grp, ord], |r| r.get::<_, i64>(0))? as usize
        };
        Ok(Some(Near {
            pos,
            in_group,
            total: self.info.items,
            prev: side("SELECT key, title, grp FROM entry WHERE ord < ?1 ORDER BY ord DESC LIMIT 1")?,
            next: side("SELECT key, title, grp FROM entry WHERE ord > ?1 ORDER BY ord LIMIT 1")?,
        }))
    }

    /// 차례에 없는 키면 None
    pub fn toc_near(&self, key: &str) -> rusqlite::Result<Option<Near>> {
        if self.is_book() {
            return self.book_near(key);
        }
        let Some(src) = self.toc_source() else { return Ok(None) };
        let cur = self
            .conn
            .prepare_cached(&format!("SELECT a, b, c, d, grp FROM ({src}) WHERE key = ?1"))?
            .query_row([key], |r| Ok(([r.get::<_, rusqlite::types::Value>(0)?, r.get(1)?, r.get(2)?, r.get(3)?], r.get::<_, String>(4)?)))
            .optional()?;
        let Some(cur) = cur else { return Ok(None) };
        let ([a, b, c, d], grp) = &cur;
        let args = rusqlite::params![a, b, c, d];
        // 이 항목까지 몇 개인가(in_group 이면 같은 묶음 안에서만)
        let count = |in_group: bool| -> rusqlite::Result<usize> {
            let sql = format!("SELECT count(*) FROM ({src}) WHERE (a, b, c, d) <= (?1, ?2, ?3, ?4)");
            let n: i64 = if in_group {
                self.conn.prepare_cached(&format!("{sql} AND grp = ?5"))?.query_row(rusqlite::params![a, b, c, d, grp], |r| r.get(0))?
            } else {
                self.conn.prepare_cached(&sql)?.query_row(args, |r| r.get(0))?
            };
            Ok(n as usize)
        };
        let side = |cmp: &str, dir: &str| -> rusqlite::Result<Option<EntryLine>> {
            let mut st = self.conn.prepare_cached(&format!(
                "SELECT key, title, grp FROM ({src}) WHERE (a, b, c, d) {cmp} (?1, ?2, ?3, ?4)
                 ORDER BY a {dir}, b {dir}, c {dir}, d {dir} LIMIT 1"
            ))?;
            let mut rows = st.query_map(args, |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?;
            let Some((key, title, grp)) = rows.next().transpose()? else { return Ok(None) };
            let title = match key.strip_prefix('n').and_then(|n| n.parse().ok()) {
                Some(id) => self.note(id)?.map(|n| note_title(&n)).unwrap_or(title),
                None => title,
            };
            let group = if self.info.kind == Kind::Commentary { book_name(grp.parse().unwrap_or(0)) } else { grp };
            Ok(Some(EntryLine { key, title, group, preview: String::new() }))
        };
        Ok(Some(Near {
            pos: count(false)?,
            in_group: count(true)?,
            total: self.info.items,
            prev: side("<", "DESC")?,
            next: side(">", "ASC")?,
        }))
    }

    /// 주석의 항목 하나(키는 모듈 설명을 본다)
    pub fn note_piece(&self, key: &str) -> rusqlite::Result<Option<NotePiece>> {
        if self.info.kind != Kind::Commentary {
            return Ok(None);
        }
        if let Some(id) = key.strip_prefix('n').and_then(|n| n.parse::<i64>().ok()) {
            return Ok(self.note(id)?.map(NotePiece::Note));
        }
        let Some((book, part)) = key.strip_prefix('i').and_then(|s| s.split_once('/')) else { return Ok(None) };
        let Ok(book) = book.parse::<u8>() else { return Ok(None) };
        Ok(self.intro(book, part)?.map(NotePiece::Intro))
    }

    /// 주석 항목의 이름(목차와 같다)과 묶음(성경 책 이름)
    pub fn note_piece_title(&self, p: &NotePiece) -> (String, String) {
        match p {
            NotePiece::Intro(i) => (i.title.clone(), book_name(i.book.into())),
            NotePiece::Note(n) => (note_title(n), book_name((n.from / 1_000_000).into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::import::{check, write};
    use crate::store::Store;

    fn make(kind: &str, lines: &[&str]) -> (tempfile::TempDir, Store) {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        let vers = if kind == "주석" { r#","versification":"기준""# } else { "" };
        std::fs::write(
            src.join("manifest.json"),
            format!(
                r#"{{"format":"scriptura/1","id":"x","kind":"{kind}","title":"시험","language":"ko"{vers},"source":"시험","license":"시험","made":"2026-12-04","series":"사전","series_order":7}}"#
            ),
        )
        .unwrap();
        std::fs::write(src.join("data.jsonl"), lines.join("\n")).unwrap();
        let (rep, prep) = check(&src);
        assert!(rep.errors.is_empty(), "{:?}", rep.errors);
        let file = d.path().join("x.scriptura");
        write(&prep.unwrap(), &file, false).unwrap();
        let s = Store::open(&file).unwrap();
        (d, s)
    }

    fn keys(s: &Store, g: &str) -> Vec<String> {
        s.toc("", g, 0, 50).unwrap().1.into_iter().map(|e| e.key).collect()
    }

    #[test]
    fn 책은_적힌_차례로_앞뒤를_찾는다() {
        let (_d, s) = make(
            "책",
            &[
                r#"{"id":"c3","title":"요한복음 3장","group":"신약","body":"가"}"#,
                r#"{"id":"a1","title":"창세기 1장","group":"구약","body":"나"}"#,
                r#"{"id":"b2","title":"마태복음 1장","group":"신약","body":"다"}"#,
            ],
        );
        assert_eq!((s.info.series.as_str(), s.info.series_order, s.info.items), ("사전", 7, 3));
        let n = s.toc_near("a1").unwrap().unwrap();
        assert_eq!((n.pos, n.in_group, n.total), (2, 1, 3));
        assert_eq!(s.toc_near("b2").unwrap().unwrap().in_group, 2);
        assert_eq!(n.prev.unwrap().key, "c3");
        assert_eq!(n.next.unwrap().key, "b2");
        let first = s.toc_near("c3").unwrap().unwrap();
        assert!(first.prev.is_none());
        assert_eq!(first.pos, 1);
        assert!(s.toc_near("없음").unwrap().is_none());
    }

    #[test]
    fn 사전과_문헌은_목록과_같은_차례() {
        let (_d, s) = make(
            "사전",
            &[
                r#"{"key":"b","title":"나무","body":"가"}"#,
                r#"{"key":"a","title":"가지","body":"나"}"#,
                r#"{"key":"c","title":"다리","body":"다"}"#,
            ],
        );
        assert_eq!(keys(&s, ""), ["a", "b", "c"]);
        let n = s.toc_near("b").unwrap().unwrap();
        assert_eq!((n.pos, n.prev.unwrap().key, n.next.unwrap().key), (2, "a".to_string(), "c".to_string()));
        let (_d2, s) = make(
            "문헌",
            &[
                r#"{"id":"1","title":"가","group":"을","body":"가"}"#,
                r#"{"id":"2","title":"나","group":"갑","body":"나"}"#,
                r#"{"id":"3","title":"다","group":"갑","body":"다"}"#,
            ],
        );
        // 묶음 → 제목: 갑(나, 다) → 을(가)
        let n = s.toc_near("3").unwrap().unwrap();
        assert_eq!((n.pos, n.prev.unwrap().key, n.next.unwrap().key), (2, "2".to_string(), "1".to_string()));
    }

    #[test]
    fn 주석은_성경_책_차례로_서론_먼저() {
        let (_d, s) = make(
            "주석",
            &[
                r#"{"from":"MAT 5:3","to":"MAT 5:4","label":"","title":"","body":"둘"}"#,
                r#"{"from":"GEN 1:1","to":"GEN 1:1","label":"1:1","title":"태초에","body":"처음"}"#,
                r#"{"from":"MAT 5:1","to":"MAT 7:29","label":"5:1~7:29","title":"산상수훈","body":"산"}"#,
                r#"{"book":"MAT","part":"연구","title":"마태복음 연구","body":"연구 글"}"#,
                r#"{"book":"MAT","part":"서론","title":"마태복음 서론","body":"서론 글"}"#,
            ],
        );
        assert_eq!(s.info.items, 5);
        assert_eq!(s.toc_groups().unwrap(), [("창세기".to_string(), 1), ("마태복음".to_string(), 4)]);
        let (n, items) = s.toc("", "마태복음", 0, 50).unwrap();
        assert_eq!(n, 4);
        let titles: Vec<&str> = items.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(titles, ["마태복음 서론", "마태복음 연구", "5:1~7:29 산상수훈", "5:3~4"]);
        assert_eq!(items[0].key, "i40/서론");
        // 찾기: 범위 표기와 제목
        assert_eq!(s.toc("산상", "", 0, 50).unwrap().0, 1);
        assert_eq!(s.toc("5:3", "", 0, 50).unwrap().0, 1);
        // 앞뒤는 책을 넘어간다
        let near = s.toc_near("i40/서론").unwrap().unwrap();
        assert_eq!((near.pos, near.in_group), (2, 1));
        let prev = near.prev.unwrap();
        assert_eq!((prev.title.as_str(), prev.group.as_str()), ("1:1 태초에", "창세기"));
        assert_eq!(near.next.unwrap().key, "i40/연구");
        let last = items.last().unwrap();
        let piece = s.note_piece(&last.key).unwrap().unwrap();
        assert_eq!(s.note_piece_title(&piece), ("5:3~4".to_string(), "마태복음".to_string()));
        assert!(s.note_piece("i40/없음").unwrap().is_none());
        assert!(s.note_piece("n999").unwrap().is_none());
    }
}
