//! 자료 파일 하나(읽기 전용). 찾기는 search, 자료 파일들이 모인 서가는 library.
//!
//! 자료 파일의 표는 import/write.rs 의 TABLES 를 본다.
//! 절은 두 가지 주소를 가진다. seq = 그 자료의 장절, anchor..anchor_to = 대응하는 기준 장절.
//! 본문 화면은 기준 장절(anchor)로 줄을 맞추고, 검색 결과는 그 자료의 장절(seq)로 보여 준다.

mod library;
mod search;

pub use library::{fill_empty_library, library_dir, Library};
pub use search::DocRef;

use crate::import::{Entry, Intro, Note, Token, XrefGroup, FORMAT};
use crate::kind::Kind;
use crate::markdown::preview;
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use scriptura_core::{tr, VerseRef};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const EXT: &str = "scriptura";

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct Info {
    pub id: String,
    pub kind: Kind,
    pub title: String,
    pub language: String,
    pub direction: String,
    pub source: String,
    pub license: String,
    pub made: String,
    /// 원어분석의 품사 코드 체계(없으면 빈 글)
    pub morph: String,
    /// 서재의 책장 갈래와 갈래 안의 차례(manifest 의 series, series_order. 없으면 빈 글과 0)
    pub series: String,
    pub series_order: i64,
    /// 한두 줄 소개(manifest 의 about. 없으면 빈 글)
    pub about: String,
    /// 서재에서 읽는 항목 수(사전·문헌·책의 항목, 주석의 책 글과 문단. 그 밖의 자료는 0)
    pub items: usize,
}

#[derive(Debug, Clone)]
pub struct Row {
    pub r: VerseRef,
    pub text: String,
    pub anchor: u32,
    pub anchor_to: u32,
    pub map: String,
}

pub struct Store {
    pub info: Info,
    /// 연 자료 파일. 파일 이름이 ID 와 다를 수 있다
    pub path: PathBuf,
    pub(crate) conn: Connection,
}

/// 어떤 절을 언급한 글 하나
#[derive(Debug, Clone, PartialEq)]
pub enum Mention {
    /// 주석 문단. id 는 note 로 읽는다. label 은 원고의 범위 표기(없으면 빈 글)
    Note { id: i64, from: u32, to: u32, label: String, title: String },
    /// 책 글(서론, 연구 …)
    Intro { book: u8, part: String, title: String },
    /// 사전 항목, 문헌의 글
    Entry { key: String, title: String },
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct EntryLine {
    pub key: String,
    pub title: String,
    pub group: String,
    pub preview: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct StrongUse {
    /// 그 자료의 절 ID
    pub seq: u32,
    pub w: String,
    pub alt: Option<String>,
    pub lemma: Option<String>,
    /// 대응 번역어: 역본 ID → 낱말
    pub gloss: std::collections::BTreeMap<String, String>,
}

pub(crate) const PREVIEW: usize = 60;

impl Store {
    pub fn open(path: &Path) -> Result<Store, String> {
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)
            .map_err(|e| {
                let p = path.display();
                tr!(ko: "{p}: 열지 못함 ({e})", en: "{p}: couldn't open ({e})")
            })?;
        let meta: HashMap<String, String> = conn
            .prepare("SELECT k, v FROM meta")
            .and_then(|mut s| s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
            .map_err(|e| {
                let p = path.display();
                tr!(ko: "{p}: 자료 파일이 아님 ({e})", en: "{p}: not a Scriptura data file ({e})")
            })?;
        let g = |k: &str| meta.get(k).cloned().unwrap_or_default();
        let Some(kind) = Kind::from_name(&g("kind")).filter(|_| g("format") == FORMAT) else {
            let p = path.display();
            return Err(tr!(ko: "{p}: 알 수 없는 자료 형식", en: "{p}: unknown data format"));
        };
        let info = Info {
            id: g("id"),
            kind,
            title: g("title"),
            language: g("language"),
            direction: g("direction"),
            source: g("source"),
            license: g("license"),
            made: g("made"),
            morph: g("morph"),
            series: g("series"),
            series_order: g("series_order").parse().unwrap_or(0),
            about: g("about"),
            items: 0,
        };
        let mut store = Store { info, path: path.to_path_buf(), conn };
        store.info.items = store.count_items().map_err(|e| {
            let p = path.display();
            tr!(ko: "{p}: 항목을 세지 못함 ({e})", en: "{p}: couldn't count the items ({e})")
        })?;
        Ok(store)
    }

    /// 기준 절 하나를 언급한 글들. 주석 문단(성경 순서), 책 글, 항목(제목 순)의 차례이고 글마다 한 번이다.
    /// 그 절을 다루는 주석 문단은 뺀다(notes_at 으로 이미 보인다).
    pub fn mentions_at(&self, anchor: u32) -> rusqlite::Result<Vec<Mention>> {
        let mut out = Vec::new();
        let book = VerseRef::book_floor(anchor);
        // 이 절에 걸리는 색인 줄의 글들
        let hit = "SELECT item FROM cite WHERE from_id BETWEEN ?2 AND ?1 AND to_id >= ?1 AND src =";
        if self.info.kind == Kind::Commentary {
            let mut st = self.conn.prepare_cached(&format!(
                "SELECT id, from_id, to_id, label, title FROM note
                 WHERE id IN ({hit} 'note') AND NOT (from_id <= ?1 AND to_id >= ?1)
                 ORDER BY from_id, to_id, id"
            ))?;
            let rows = st.query_map([anchor, book], |r| {
                Ok(Mention::Note { id: r.get(0)?, from: r.get(1)?, to: r.get(2)?, label: r.get(3)?, title: r.get(4)? })
            })?;
            for r in rows {
                out.push(r?);
            }
            let mut st = self.conn.prepare_cached(&format!(
                "SELECT book, part, title FROM intro WHERE rowid IN ({hit} 'intro')
                 ORDER BY book, CASE part WHEN '서론' THEN 0 ELSE 1 END, part"
            ))?;
            let rows = st.query_map([anchor, book], |r| Ok(Mention::Intro { book: r.get(0)?, part: r.get(1)?, title: r.get(2)? }))?;
            for r in rows {
                out.push(r?);
            }
        }
        if self.has_entries() {
            let mut st = self
                .conn
                .prepare_cached(&format!("SELECT key, title FROM entry WHERE key IN ({hit} 'entry') ORDER BY title, key"))?;
            let rows = st.query_map([anchor, book], |r| Ok(Mention::Entry { key: r.get(0)?, title: r.get(1)? }))?;
            for r in rows {
                out.push(r?);
            }
        }
        Ok(out)
    }

    /// 주석 문단 한 줄(SELECT 머리 NOTE_COLS 차례)을 읽는다
    fn note_row(r: &rusqlite::Row) -> rusqlite::Result<Note> {
        Ok(Note { from: r.get(0)?, to: r.get(1)?, label: r.get(2)?, title: r.get(3)?, body: r.get(4)?, author: r.get(5)? })
    }

    /// 책 글 한 줄(book, part, title, body, author 차례)을 읽는다
    fn intro_row(r: &rusqlite::Row) -> rusqlite::Result<Intro> {
        Ok(Intro { book: r.get(0)?, part: r.get(1)?, title: r.get(2)?, body: r.get(3)?, author: r.get(4)? })
    }

    /// 주석 문단 하나(mentions_at 의 id)
    pub fn note(&self, id: i64) -> rusqlite::Result<Option<Note>> {
        if self.info.kind != Kind::Commentary {
            return Ok(None);
        }
        let mut st = self.conn.prepare_cached("SELECT from_id, to_id, label, title, body, author FROM note WHERE id = ?1")?;
        let mut rows = st.query_map([id], Self::note_row)?;
        rows.next().transpose()
    }

    fn rows_where(&self, cond: &str, args: &[&dyn rusqlite::ToSql]) -> rusqlite::Result<Vec<Row>> {
        let sql = format!("SELECT book, ch, v, text, anchor, anchor_to, map FROM verse WHERE {cond} ORDER BY anchor, seq");
        let mut st = self.conn.prepare_cached(&sql)?;
        let rows = st.query_map(args, |r| {
            Ok(Row {
                r: VerseRef::new(r.get(0)?, r.get(1)?, r.get(2)?),
                text: r.get(3)?,
                anchor: r.get(4)?,
                anchor_to: r.get(5)?,
                map: r.get(6)?,
            })
        })?;
        rows.collect()
    }

    /// Kind::has_verses. 사전 등은 절 표가 비어 있다
    pub fn has_verses(&self) -> bool {
        self.info.kind.has_verses()
    }

    /// Kind::has_entries
    pub fn has_entries(&self) -> bool {
        self.info.kind.has_entries()
    }

    /// 서재의 책인가(Kind::Book)
    pub fn is_book(&self) -> bool {
        self.info.kind == Kind::Book
    }

    pub fn entry(&self, key: &str) -> rusqlite::Result<Option<Entry>> {
        if !self.has_entries() {
            return Ok(None);
        }
        let mut st = self.conn.prepare_cached("SELECT key, title, aliases, body, grp FROM entry WHERE key = ?1")?;
        let mut rows = st.query_map([key], |r| {
            let aliases: String = r.get(2)?;
            Ok(Entry {
                key: r.get(0)?,
                title: r.get(1)?,
                aliases: serde_json::from_str(&aliases).unwrap_or_default(),
                body: r.get(3)?,
                group: r.get(4)?,
            })
        })?;
        rows.next().transpose()
    }

    /// 항목 목록: 키, 제목, 별칭에 `query` 가 들어 있는 것(빈 글이면 모두). `group` 이 비어 있지 않으면 그 묶음만.
    /// 이름이 꼭 같은 항목이 먼저, 그다음 제목 순(문헌은 묶음 → 제목, 서재의 책은 책의 차례). 돌려주는 값 = (맞는 항목 수, offset 부터 limit 개)
    pub fn entry_list(&self, query: &str, group: &str, offset: usize, limit: usize) -> rusqlite::Result<(usize, Vec<EntryLine>)> {
        if !self.has_entries() {
            return Ok((0, Vec::new()));
        }
        let q = query.trim().to_lowercase();
        // 주어진 거르기만 조건에 넣는다. "?1 = '' OR …" 꼴은 색인을 못 써서 큰 자료(10만 항목)에서 표 전체를 읽는다
        let mut conds: Vec<String> = Vec::new();
        let mut args: Vec<(&str, &dyn rusqlite::ToSql)> = Vec::new();
        if !q.is_empty() {
            conds.push("e.key IN (SELECT key FROM entry_name WHERE instr(name, :q) > 0)".into());
            args.push((":q", &q));
        }
        if !group.is_empty() {
            conds.push("e.grp = :g".into());
            args.push((":g", &group));
        }
        let cond = if conds.is_empty() { "1".to_string() } else { conds.join(" AND ") };
        let total: i64 = self.conn.prepare_cached(&format!("SELECT count(*) FROM entry e WHERE {cond}"))?.query_row(&args[..], |r| r.get(0))?;
        // 문헌은 묶음 → 제목(열람실의 앞 편·다음 편 차례와 같다)
        let order = match self.info.kind {
            Kind::Book => "e.ord",
            Kind::Literature => "e.grp, e.title, length(e.key), e.key",
            _ => "e.title, length(e.key), e.key",
        };
        // 찾는 말이 없으면 "이름이 꼭 같은 것 먼저"는 모든 줄에 같으니 빼서, 차례 색인(entry_ord, entry_grp)으로 바로 읽게 한다
        let exact_first = if q.is_empty() { "" } else { "NOT EXISTS (SELECT 1 FROM entry_name n WHERE n.name = :q AND n.key = e.key), " };
        // 건너뛸 줄은 키만 세고 본문은 고른 줄만 읽는다(목차를 깊은 자리에서 펼칠 때 표의 줄을 다 읽지 않게).
        // 미리 보기는 찾는 말이 있을 때만 보이므로 그때만 본문을 읽는다
        let body = if q.is_empty() { "''" } else { "e.body" };
        let mut st = self.conn.prepare_cached(&format!(
            "SELECT e.key, e.title, e.grp, {body} FROM entry e
             WHERE e.key IN (SELECT e.key FROM entry e WHERE {cond} ORDER BY {exact_first}{order} LIMIT :lim OFFSET :off)
             ORDER BY {exact_first}{order}"
        ))?;
        let (lim, off) = (limit as i64, offset as i64);
        args.push((":lim", &lim));
        args.push((":off", &off));
        let rows = st.query_map(&args[..], |r| {
            let body: String = r.get(3)?;
            let preview = if body.is_empty() { String::new() } else { preview(&body, PREVIEW) };
            Ok(EntryLine { key: r.get(0)?, title: r.get(1)?, group: r.get(2)?, preview })
        })?;
        Ok((total as usize, rows.collect::<rusqlite::Result<_>>()?))
    }

    /// 문헌의 묶음들과 글 수(이름 순). 서재의 책은 책에 처음 나오는 차례
    pub fn entry_groups(&self) -> rusqlite::Result<Vec<(String, usize)>> {
        if !matches!(self.info.kind, Kind::Literature | Kind::Book) {
            return Ok(Vec::new());
        }
        let order = if self.is_book() { "min(ord)" } else { "grp" };
        let mut st =
            self.conn.prepare_cached(&format!("SELECT grp, count(*) FROM entry WHERE grp <> '' GROUP BY grp ORDER BY {order}"))?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as usize)))?;
        rows.collect()
    }

    pub fn media(&self, name: &str) -> rusqlite::Result<Option<(String, Vec<u8>)>> {
        if !self.has_entries() {
            return Ok(None);
        }
        let mut st = self.conn.prepare_cached("SELECT mime, data FROM media WHERE name = ?1")?;
        let mut rows = st.query_map([name], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.next().transpose()
    }

    /// 기준 절 하나를 다루는 주석 문단들(id, 문단). 좁은 범위부터, 같으면 앞 절부터
    pub fn notes_at(&self, anchor: u32) -> rusqlite::Result<Vec<(i64, Note)>> {
        if self.info.kind != Kind::Commentary {
            return Ok(Vec::new());
        }
        let mut st = self.conn.prepare_cached(
            "SELECT from_id, to_id, label, title, body, author, id FROM note
             WHERE from_id <= ?1 AND to_id >= ?1 AND from_id >= ?2
             ORDER BY to_id - from_id, from_id, id",
        )?;
        let rows = st.query_map([anchor, VerseRef::book_floor(anchor)], |r| Ok((r.get(6)?, Self::note_row(r)?)))?;
        rows.collect()
    }

    /// 기준 절 하나에서 이어지는 참조 묶음들(원본 순서)
    pub fn xrefs_at(&self, anchor: u32) -> rusqlite::Result<Vec<XrefGroup>> {
        if self.info.kind != Kind::Reference {
            return Ok(Vec::new());
        }
        let mut st = self.conn.prepare_cached(
            "SELECT grp, label, to_from, to_to FROM xref WHERE from_id = ?1 ORDER BY grp, ord",
        )?;
        let mut out: Vec<XrefGroup> = Vec::new();
        let mut last = -1i64;
        let rows = st.query_map([anchor], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get(2)?, r.get(3)?)))?;
        for row in rows {
            let (g, label, a, b) = row?;
            match out.last_mut().filter(|_| g == last) {
                Some(group) => group.to.push((a, b)),
                None => out.push(XrefGroup { from: anchor, label, to: vec![(a, b)] }),
            }
            last = g;
        }
        Ok(out)
    }

    /// 한 장에서 주석이 붙은 기준 절들(본문 절 번호 표시용)
    pub fn noted_verses(&self, book: u8, chapter: u16) -> rusqlite::Result<Vec<u32>> {
        if self.info.kind != Kind::Commentary {
            return Ok(Vec::new());
        }
        let (lo, hi) = VerseRef::chapter_span(book, chapter);
        self.seqs("SELECT DISTINCT from_id FROM note WHERE from_id BETWEEN ?1 AND ?2 ORDER BY from_id", &[&lo, &hi])
    }

    /// 책 하나에 붙은 글들(서론, 연구 …)
    pub fn intros(&self, book: u8) -> rusqlite::Result<Vec<Intro>> {
        if self.info.kind != Kind::Commentary {
            return Ok(Vec::new());
        }
        let mut st = self.conn.prepare_cached(
            "SELECT book, part, title, body, author FROM intro WHERE book = ?1 ORDER BY CASE part WHEN '서론' THEN 0 ELSE 1 END, part",
        )?;
        let rows = st.query_map([book], Self::intro_row)?;
        rows.collect()
    }

    pub fn intro(&self, book: u8, part: &str) -> rusqlite::Result<Option<Intro>> {
        if self.info.kind != Kind::Commentary {
            return Ok(None);
        }
        let mut st = self.conn.prepare_cached("SELECT book, part, title, body, author FROM intro WHERE book = ?1 AND part = ?2")?;
        st.query_row(params![book, part], Self::intro_row).optional()
    }

    /// 기준 장절의 한 장에 걸리는 절들 (앞 장에서 이어져 들어오는 절 포함)
    pub fn basis_chapter(&self, book: u8, chapter: u16) -> rusqlite::Result<Vec<Row>> {
        if !self.has_verses() {
            return Ok(Vec::new());
        }
        let (lo, hi) = VerseRef::chapter_span(book, chapter);
        // 앞 장에서 이어지는 절도 같은 책 안이다. 아래 끝(?3)이 없으면 색인 전체를 훑는다
        let start = VerseRef::new(book, 0, 0).id();
        self.rows_where("(anchor BETWEEN ?1 AND ?2) OR (anchor < ?1 AND anchor_to >= ?1 AND anchor >= ?3)", &[&lo, &hi, &start])
    }

    /// 한 줄 뜻(본문의 첫 인용 줄 "> 뜻")이 `query` 로 시작하는 Strong 항목: (번호, 원어, 뜻).
    /// 뜻이 꼭 같은 것이 먼저, 그다음 번호 차례(G, H)
    pub fn strong_by_meaning(&self, query: &str, limit: usize) -> rusqlite::Result<Vec<(String, String, String)>> {
        let q = query.trim();
        if self.info.kind != Kind::Dictionary || q.is_empty() {
            return Ok(Vec::new());
        }
        let at = format!("\n> {q}");
        let same = format!("{at}\n");
        let mut st = self.conn.prepare_cached(
            "SELECT key, title, aliases, body FROM entry WHERE key >= 'G' AND key < 'I' AND key GLOB '[HG][1-9]*' AND instr(char(10) || body, ?1) > 0
             ORDER BY instr(char(10) || body || char(10), ?2) = 0, substr(key, 1, 1), length(key), key",
        )?;
        let rows = st.query_map([at.as_str(), same.as_str()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        let mut out = Vec::new();
        for row in rows {
            let (key, title, aliases, body): (String, String, String, String) = row?;
            // 첫 인용 줄만 본다(본문 가운데의 인용은 뜻이 아니다)
            let Some(gloss) = body.lines().find_map(|l| l.strip_prefix("> ")).filter(|g| g.starts_with(q)) else { continue };
            let word = serde_json::from_str::<Vec<String>>(&aliases).unwrap_or_default().into_iter().next().unwrap_or(title);
            out.push((key, word, gloss.to_string()));
            if out.len() == limit {
                break;
            }
        }
        Ok(out)
    }

    pub fn at_anchor(&self, id: u32) -> rusqlite::Result<Vec<Row>> {
        if !self.has_verses() {
            return Ok(Vec::new());
        }
        self.rows_where("anchor <= ?1 AND anchor_to >= ?1 AND anchor >= ?2", &[&id, &VerseRef::book_floor(id)])
    }

    /// 그 자료의 장절(seq)로 절 하나
    pub fn verse(&self, seq: u32) -> rusqlite::Result<Option<Row>> {
        Ok(self.rows_where("seq = ?1", &[&seq])?.pop())
    }

    /// 여러 절을 한꺼번에(검색 결과처럼 많을 때). 돌려주는 차례 = seqs 의 차례, 없는 seq 는 빠진다
    pub fn verses(&self, seqs: &[u32]) -> rusqlite::Result<Vec<Row>> {
        const CHUNK: usize = 500;
        let mut found: std::collections::HashMap<u32, Row> = std::collections::HashMap::with_capacity(seqs.len());
        for part in seqs.chunks(CHUNK) {
            let marks = vec!["?"; part.len()].join(",");
            let args: Vec<&dyn rusqlite::ToSql> = part.iter().map(|s| s as &dyn rusqlite::ToSql).collect();
            let mut st = self.conn.prepare_cached(&format!(
                "SELECT seq, book, ch, v, text, anchor, anchor_to, map FROM verse WHERE seq IN ({marks})"
            ))?;
            let rows = st.query_map(args.as_slice(), |r| {
                Ok((
                    r.get::<_, u32>(0)?,
                    Row {
                        r: VerseRef::new(r.get(1)?, r.get(2)?, r.get(3)?),
                        text: r.get(4)?,
                        anchor: r.get(5)?,
                        anchor_to: r.get(6)?,
                        map: r.get(7)?,
                    },
                ))
            })?;
            for row in rows {
                let (seq, row) = row?;
                found.insert(seq, row);
            }
        }
        Ok(seqs.iter().filter_map(|s| found.remove(s)).collect())
    }

    /// Kind::has_texts
    pub fn has_texts(&self) -> bool {
        self.info.kind.has_texts()
    }

    pub fn has_tokens(&self) -> bool {
        self.info.kind == Kind::Original
    }

    /// 그 자료의 절(seq) 하나의 단어들. 원어분석이 아니면 빈 목록
    pub fn tokens(&self, seq: u32) -> rusqlite::Result<Vec<Token>> {
        if !self.has_tokens() {
            return Ok(Vec::new());
        }
        let mut st = self.conn.prepare_cached(
            "SELECT w, alt, lemma, strong, morph, morph_text, gloss, mark FROM token WHERE seq = ?1 ORDER BY n",
        )?;
        let scheme = scriptura_core::morph::scheme(&self.info.morph);
        let rows = st.query_map([seq], |r| {
            let gloss: Option<String> = r.get(6)?;
            let morph: Option<String> = r.get(4)?;
            let expanded = scheme.zip(morph.as_deref()).and_then(|(s, m)| scriptura_core::morph::expand(s, m));
            Ok(Token {
                morph_full: expanded.as_ref().map(|e| e.full.clone()),
                morph_short: expanded.map(|e| e.short),
                w: r.get(0)?,
                alt: r.get(1)?,
                lemma: r.get(2)?,
                strong: r.get(3)?,
                morph: r.get(4)?,
                morph_text: r.get(5)?,
                gloss: gloss.and_then(|g| serde_json::from_str(&g).ok()).unwrap_or_default(),
                mark: r.get(7)?,
            })
        })?;
        rows.collect()
    }

    /// Strong 번호가 같은 단어 전부(그 자료의 절 순서, 절 안의 순서). 기본 번호(H1254)로 물으면 세분 번호(H1254A…)의 단어도 함께 준다.
    /// 원어분석이 아니면 빈 목록
    pub fn strong_uses(&self, strong: &str) -> rusqlite::Result<Vec<StrongUse>> {
        if !self.has_tokens() {
            return Ok(Vec::new());
        }
        let mut st = self.conn.prepare_cached("SELECT seq, w, alt, lemma, gloss FROM token WHERE strong = ?1 OR strong GLOB ?2 ORDER BY seq, n")?;
        let sub = if crate::text::strong_base(strong).is_some() { String::new() } else { format!("{strong}[A-Z]") };
        let rows = st.query_map([strong, sub.as_str()], |r| {
            let gloss: Option<String> = r.get(4)?;
            Ok(StrongUse {
                seq: r.get(0)?,
                w: r.get(1)?,
                alt: r.get(2)?,
                lemma: r.get(3)?,
                gloss: gloss.and_then(|g| serde_json::from_str(&g).ok()).unwrap_or_default(),
            })
        })?;
        rows.collect()
    }

    pub(super) fn seqs(&self, sql: &str, args: &[&dyn rusqlite::ToSql]) -> rusqlite::Result<Vec<u32>> {
        let mut st = self.conn.prepare_cached(sql)?;
        let rows = st.query_map(args, |r| r.get(0))?;
        rows.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::{check, write};
    use crate::testing::sample;
    use scriptura_core::parse_query;

    #[test]
    fn 기준_장절로_읽기() {
        let (_d, s) = sample();
        let rows = s.basis_chapter(22, 6).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].map, "걸침");
        // 아가 6:14(기준)에도 걸린다
        assert_eq!(s.at_anchor(VerseRef::new(22, 6, 14).id()).unwrap().len(), 1);
        assert_eq!(s.at_anchor(VerseRef::new(22, 7, 1).id()).unwrap().len(), 0);
        assert_eq!(s.basis_chapter(43, 6).unwrap().len(), 3);
    }

    #[test]
    fn 원어분석() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(
            src.join("manifest.json"),
            r#"{"format":"scriptura/1","id":"o","kind":"원어분석","title":"원어","language":"hbo","direction":"rtl","versification":"자체","morph":"oshb","source":"시험","license":"시험","made":"2026-11-29"}"#,
        )
        .unwrap();
        std::fs::write(
            src.join("data.jsonl"),
            [
                r#"{"ref":"PSA 3:1","words":[{"w":"מִזְמוֹר","strong":"H4210","gloss":{"krv":"지은 시"}}]}"#,
                r#"{"ref":"PSA 3:2","words":[{"w":"יְהוָה","lemma":"יְהוָֹה","strong":"H3068","morph":"HNp","morph_text":"명고"},{"w":"ס","mark":true}]}"#,
                r#"{"ref":"MRK 16:21","words":[{"w":"","alt":"Πάντα","strong":"G3956"},{"w":"","alt":"x","strong":"G3956A"}]}"#,
            ]
            .join("\n"),
        )
        .unwrap();
        std::fs::write(
            src.join("versification.jsonl"),
            [r#"{"ref":"PSA 3:1","to":"PSA 3:1","kind":"합침"}"#, r#"{"ref":"PSA 3:2","to":"PSA 3:1","kind":"합침"}"#, r#"{"ref":"MRK 16:21","to":"MRK 16:20","kind":"합침"}"#].join("\n"),
        )
        .unwrap();
        let (rep, prep) = check(&src);
        assert!(rep.errors.is_empty(), "{:?}", rep.errors);
        assert!(rep.notes.iter().any(|n| n.contains("다른 본문에만")), "{:?}", rep.notes);
        let file = d.path().join("o.scriptura");
        write(&prep.unwrap(), &file, false).unwrap();
        let s = Store::open(&file).unwrap();
        // 시편 표제(원문 3:1)와 원문 3:2 가 기준 3:1 에 함께 걸린다
        let rows = s.at_anchor(VerseRef::new(19, 3, 1).id()).unwrap();
        assert_eq!(rows.iter().map(|r| r.r.verse).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(rows[1].text, "יְהוָה");
        let t = s.tokens(rows[1].r.id()).unwrap();
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].strong.as_deref(), Some("H3068"));
        assert_eq!(t[0].morph_text.as_deref(), Some("명고"));
        assert_eq!(t[0].morph_full.as_deref(), Some("고유명사"));
        assert_eq!(t[0].morph_short.as_deref(), Some("명고"));
        assert!(t[1].mark);
        let t = s.tokens(VerseRef::new(19, 3, 1).id()).unwrap();
        assert_eq!(t[0].gloss.get("krv").map(String::as_str), Some("지은 시"));
        let u = s.strong_uses("H3068").unwrap();
        assert_eq!(u.len(), 1);
        assert_eq!((u[0].seq, u[0].w.as_str(), u[0].lemma.as_deref()), (VerseRef::new(19, 3, 2).id(), "יְהוָה", Some("יְהוָֹה")));
        assert_eq!(s.strong_uses("H4210").unwrap()[0].gloss.get("krv").map(String::as_str), Some("지은 시"));
        assert!(s.strong_uses("H1").unwrap().is_empty());
        // 기본 번호는 세분 번호의 쓰임도 함께, 세분 번호는 자기 것만
        assert_eq!(s.strong_uses("G3956").unwrap().len(), 2);
        assert_eq!(s.strong_uses("G3956A").unwrap().len(), 1);
        let t = s.tokens(VerseRef::new(41, 16, 21).id()).unwrap();
        assert_eq!((t[0].w.as_str(), t[0].alt.as_deref()), ("", Some("Πάντα")));
        // 원문 낱말로 검색된다
        assert_eq!(s.search(&parse_query("יְהוָה"), (1, 66)).unwrap(), [VerseRef::new(19, 3, 2).id()]);
    }

    #[test]
    fn 사전() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(
            src.join("manifest.json"),
            r#"{"format":"scriptura/1","id":"g","kind":"사전","title":"사전","language":"ko","source":"시험","license":"시험","made":"2026-11-29"}"#,
        )
        .unwrap();
        std::fs::write(
            src.join("data.jsonl"),
            [
                r#"{"key":"G26","title":"아가페","aliases":["ἀγάπη"],"body":"사랑 [요 5:42](ref:JHN 5:42) [잘못](ref:JHN 99:1)"}"#,
                r#"{"key":"G25","title":"아가파오","body":"[아가페](item:g/G26)"}"#,
            ]
            .join("\n"),
        )
        .unwrap();
        let (rep, prep) = check(&src);
        assert!(rep.errors.is_empty(), "{:?}", rep.errors);
        assert!(rep.warnings.iter().any(|w| w.contains("JHN 99:1")), "{:?}", rep.warnings);
        let file = d.path().join("g.scriptura");
        write(&prep.unwrap(), &file, false).unwrap();
        let s = Store::open(&file).unwrap();
        let e = s.entry("G26").unwrap().unwrap();
        assert_eq!((e.title.as_str(), e.aliases.as_slice()), ("아가페", ["ἀγάπη".to_string()].as_slice()));
        assert!(s.entry("G1").unwrap().is_none());
        assert!(s.at_anchor(VerseRef::new(43, 5, 42).id()).unwrap().is_empty());
    }

    #[test]
    fn 뜻으로_원어_낱말을_찾는다() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(
            src.join("manifest.json"),
            r#"{"format":"scriptura/1","id":"g","kind":"사전","title":"사전","language":"ko","source":"시험","license":"시험","made":"2026-12-17"}"#,
        )
        .unwrap();
        std::fs::write(
            src.join("data.jsonl"),
            [
                r#"{"key":"G25","title":"아가파오","aliases":["ἀγαπάω"],"body":"머리\n\n> 사랑하다\n\n1. 풀이"}"#,
                r#"{"key":"G26","title":"아가페","aliases":["ἀγάπη"],"body":"머리\n\n> 사랑\n\n1. 풀이"}"#,
                r#"{"key":"G27","title":"아가페토스","body":"머리\n\n> 친애하는\n\n> 사랑받는"}"#,
                r#"{"key":"사랑","title":"사랑","body":"> 사랑"}"#,
            ]
            .join("\n"),
        )
        .unwrap();
        let (rep, prep) = check(&src);
        assert!(rep.errors.is_empty(), "{:?}", rep.errors);
        let file = d.path().join("g.scriptura");
        write(&prep.unwrap(), &file, false).unwrap();
        let s = Store::open(&file).unwrap();
        let keys = |q: &str, n: usize| s.strong_by_meaning(q, n).unwrap().into_iter().map(|x| x.0).collect::<Vec<_>>();
        // 뜻이 꼭 같은 것이 먼저, Strong 항목이 아닌 것과 첫 뜻이 아닌 인용은 뺀다
        assert_eq!(keys("사랑", 5), ["G26", "G25"]);
        assert_eq!(keys("사랑", 1), ["G26"]);
        assert_eq!(keys("사랑하", 5), ["G25"]);
        assert!(keys("", 5).is_empty());
        assert_eq!(s.strong_by_meaning("사랑하다", 5).unwrap()[0], ("G25".to_string(), "ἀγαπάω".to_string(), "사랑하다".to_string()));
    }

    #[test]
    fn 문헌과_그림() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("src");
        std::fs::create_dir_all(src.join("media")).unwrap();
        std::fs::write(
            src.join("manifest.json"),
            r#"{"format":"scriptura/1","id":"y","kind":"문헌","title":"예화","language":"ko","source":"시험","license":"시험","made":"2026-11-29"}"#,
        )
        .unwrap();
        std::fs::write(src.join("media").join("a.jpg"), [1u8, 2, 3]).unwrap();
        std::fs::write(
            src.join("data.jsonl"),
            [
                r#"{"id":"y1","title":"나중 글","group":"기도","aliases":["믿음"],"body":"![그림](media:a.jpg)\n\n본문"}"#,
                r#"{"id":"y2","title":"가장 앞","group":"사랑","body":"![없음](media:b.jpg)"}"#,
                r#"{"id":"y3","title":"믿음","body":"묶음 없음"}"#,
                r#"{"id":"y4","title":"가난한 믿음의 사람","body":"포함"}"#,
            ]
            .join("\n"),
        )
        .unwrap();
        let (rep, prep) = check(&src);
        assert!(rep.errors.is_empty(), "{:?}", rep.errors);
        assert!(rep.warnings.iter().any(|w| w.contains("b.jpg")), "{:?}", rep.warnings);
        let file = d.path().join("y.scriptura");
        write(&prep.unwrap(), &file, false).unwrap();
        let s = Store::open(&file).unwrap();
        let keys = |q: &str, g: &str| s.entry_list(q, g, 0, 10).unwrap().1.into_iter().map(|e| e.key).collect::<Vec<_>>();
        // 묶음 → 제목 순(묶음 없는 글이 먼저)
        assert_eq!(keys("", ""), ["y4", "y3", "y1", "y2"]);
        // 목차 차례와 열람실의 앞 편·다음 편 차례가 같다
        let near = s.toc_near("y3").unwrap().unwrap();
        assert_eq!((near.pos, near.in_group), (2, 2));
        assert_eq!((near.prev.unwrap().key.as_str(), near.next.unwrap().key.as_str()), ("y4", "y1"));
        // 이름이 꼭 같은 항목(제목·별칭)이 먼저, 그 안에서는 묶음 → 제목 순
        assert_eq!(keys("믿음", ""), ["y3", "y1", "y4"]);
        assert_eq!(keys("믿", "기도"), ["y1"]);
        let (total, page) = s.entry_list("", "", 1, 1).unwrap();
        assert_eq!((total, page.len(), page[0].key.as_str()), (4, 1, "y3"));
        assert_eq!(keys("", "사랑"), ["y2"]);
        assert_eq!(s.entry_groups().unwrap(), [("기도".to_string(), 1), ("사랑".to_string(), 1)]);
        assert_eq!(s.entry("y1").unwrap().unwrap().group, "기도");
        assert_eq!(s.media("a.jpg").unwrap().unwrap(), ("image/jpeg".to_string(), vec![1, 2, 3]));
        assert!(s.media("b.jpg").unwrap().is_none());
    }

    #[test]
    fn 서재의_책은_차례대로_보이고_성경과_잇지_않는다() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(
            src.join("manifest.json"),
            r#"{"format":"scriptura/1","id":"bk","kind":"책","title":"강해","language":"ko","source":"시험","license":"시험","made":"2026-12-04","series":"주석·강해","series_order":303}"#,
        )
        .unwrap();
        std::fs::write(
            src.join("data.jsonl"),
            [
                r#"{"id":"c3","title":"요한복음 3장","group":"신약","body":"요 3:16 하나님이 세상을 이처럼"}"#,
                r#"{"id":"a1","title":"창세기 1장","group":"구약","body":"창 1:1 태초에. [다음 장](item:bk/c3)"}"#,
                r#"{"id":"b2","title":"마태복음 1장","group":"신약","body":"마 1:1"}"#,
            ]
            .join("\n"),
        )
        .unwrap();
        let (rep, prep) = check(&src);
        assert!(rep.errors.is_empty(), "{:?}", rep.errors);
        assert!(rep.notes.iter().any(|n| n.contains("서재의 책")), "{:?}", rep.notes);
        let file = d.path().join("bk.scriptura");
        write(&prep.unwrap(), &file, false).unwrap();
        let s = Store::open(&file).unwrap();
        assert!(s.is_book() && s.has_entries() && s.has_texts());
        // 제목 순이 아니라 넣은 차례, 묶음도 처음 나오는 차례
        let keys = |q: &str, g: &str| s.entry_list(q, g, 0, 10).unwrap().1.into_iter().map(|e| e.key).collect::<Vec<_>>();
        assert_eq!(keys("", ""), ["c3", "a1", "b2"]);
        assert_eq!(keys("", "신약"), ["c3", "b2"]);
        assert_eq!(s.entry_groups().unwrap(), [("신약".to_string(), 2), ("구약".to_string(), 1)]);
        // 글 속 성구가 있어도 절 연구의 「이 절을 언급한 글」에 나오지 않는다
        assert!(s.mentions_at(VerseRef::new(43, 3, 16).id()).unwrap().is_empty());
        assert!(s.mentions_at(VerseRef::new(1, 1, 1).id()).unwrap().is_empty());
        // 통합 검색에는 나온다(책의 차례로)
        let hits: Vec<String> = s.search_docs(&parse_query("*장")).unwrap().into_iter().map(|d| d.item).collect();
        assert_eq!(hits, ["c3", "a1", "b2"]);
    }

    #[test]
    fn 그림_이름에_경로를_쓸_수_없다() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(
            src.join("manifest.json"),
            r#"{"format":"scriptura/1","id":"p","kind":"사전","title":"사전","language":"ko","source":"시험","license":"시험","made":"2026-11-29"}"#,
        )
        .unwrap();
        std::fs::write(src.join("data.jsonl"), r#"{"key":"a","title":"a","body":"![x](media:../manifest.json)"}"#).unwrap();
        let (rep, prep) = check(&src);
        assert!(prep.is_none(), "{:?}", rep.errors);
    }

    #[test]
    fn 주석() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(
            src.join("manifest.json"),
            r#"{"format":"scriptura/1","id":"c","kind":"주석","title":"주석","language":"ko","versification":"기준","source":"시험","license":"시험","made":"2026-11-29"}"#,
        )
        .unwrap();
        std::fs::write(
            src.join("data.jsonl"),
            [
                r#"{"from":"MAT 5:1","to":"MAT 7:29","label":"5:1~7:29","title":"","body":"산상수훈"}"#,
                r#"{"from":"MAT 5:3","to":"MAT 5:3","label":"5:3","title":"심령이 가난한 자","body":"넓다","author":"본느"}"#,
                r#"{"from":"MAT 5:3","to":"MAT 5:4","label":"5:3~4","title":"","body":"둘"}"#,
                r#"{"book":"MAT","part":"연구","title":"마태복음 연구","body":"연구 글"}"#,
                r#"{"book":"MAT","part":"서론","title":"마태복음 서론","body":"서론 글"}"#,
            ]
            .join("
"),
        )
        .unwrap();
        let (rep, prep) = check(&src);
        assert!(rep.errors.is_empty(), "{:?}", rep.errors);
        let file = d.path().join("c.scriptura");
        write(&prep.unwrap(), &file, false).unwrap();
        let s = Store::open(&file).unwrap();
        let n = s.notes_at(VerseRef::new(40, 5, 3).id()).unwrap();
        assert_eq!(n.iter().map(|x| x.1.label.as_str()).collect::<Vec<_>>(), ["5:3", "5:3~4", "5:1~7:29"]);
        assert_eq!(n[0].1.author, "본느");
        assert_eq!(s.note(n[0].0).unwrap().unwrap().title, "심령이 가난한 자");
        assert_eq!(s.notes_at(VerseRef::new(40, 6, 9).id()).unwrap().len(), 1);
        assert!(s.notes_at(VerseRef::new(40, 8, 1).id()).unwrap().is_empty());
        assert_eq!(s.noted_verses(40, 5).unwrap(), [VerseRef::new(40, 5, 1).id(), VerseRef::new(40, 5, 3).id()]);
        assert_eq!(s.intros(40).unwrap().iter().map(|x| x.part.as_str()).collect::<Vec<_>>(), ["서론", "연구"]);
    }

    #[test]
    fn 성구_색인() {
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
            assert!(rep.notes.iter().any(|n| n.starts_with("글 속 성구 표기")), "{:?}", rep.notes);
            let file = d.path().join(format!("{id}.scriptura"));
            write(&prep.unwrap(), &file, false).unwrap();
            Store::open(&file).unwrap()
        };
        let c = make(
            "c",
            "주석",
            &[
                // 자기 범위 안의 절을 언급하는 문단은 그 절의 언급에서 빠진다
                r#"{"from":"JHN 3:16","to":"JHN 3:16","body":"요 3:16 자신"}"#,
                r#"{"from":"ROM 5:8","to":"ROM 5:8","title":"사랑","body":"(요 3:16; 요일 4:9) 다시 요 3:16"}"#,
                r#"{"from":"GEN 22:2","to":"GEN 22:2","label":"22:2","body":"요 3:14-18"}"#,
                r#"{"book":"JHN","part":"서론","title":"서론 글","body":"핵심은 요 3:16"}"#,
            ],
        );
        let id = VerseRef::new(43, 3, 16).id();
        let m = c.mentions_at(id).unwrap();
        assert_eq!(m.len(), 3, "{m:?}");
        let Mention::Note { id: first, label, .. } = &m[0] else { panic!("{m:?}") };
        assert_eq!(label, "22:2");
        assert_eq!(c.note(*first).unwrap().unwrap().body, "요 3:14-18");
        assert!(matches!(&m[1], Mention::Note { title, .. } if title == "사랑"));
        assert_eq!(m[2], Mention::Intro { book: 43, part: "서론".into(), title: "서론 글".into() });
        // 범위의 끝은 포함하고, 그 밖은 아니다
        assert_eq!(c.mentions_at(VerseRef::new(43, 3, 18).id()).unwrap().len(), 1);
        assert!(c.mentions_at(VerseRef::new(43, 3, 19).id()).unwrap().is_empty());
        assert!(c.note(999).unwrap().is_none());

        // 사전: 원본 링크와 글 속 표기를 모두 색인하고 항목마다 한 번만
        let g = make(
            "g",
            "사전",
            &[
                r#"{"key":"b","title":"나","body":"[요 3:16](ref:JHN 3:16) 그리고 요 3:16"}"#,
                r#"{"key":"a","title":"가","body":"요한복음 3장 16절"}"#,
            ],
        );
        assert_eq!(
            g.mentions_at(id).unwrap(),
            [Mention::Entry { key: "a".into(), title: "가".into() }, Mention::Entry { key: "b".into(), title: "나".into() }]
        );
    }

    #[test]
    fn 참조() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(
            src.join("manifest.json"),
            r#"{"format":"scriptura/1","id":"x","kind":"참조","title":"참조","language":"en","versification":"기준","source":"시험","license":"시험","made":"2026-11-29"}"#,
        )
        .unwrap();
        std::fs::write(
            src.join("data.jsonl"),
            [
                r#"{"from":"GEN 1:1","label":"beginning","to":["PRO 8:22-24","JHN 1:1"]}"#,
                r#"{"from":"GEN 1:1","label":"God","to":["JOS 14:1-21:45","JHN 21:99"]}"#,
            ]
            .join("
"),
        )
        .unwrap();
        let (rep, prep) = check(&src);
        assert!(rep.errors.is_empty(), "{:?}", rep.errors);
        assert!(rep.warnings.iter().any(|w| w.contains("JHN 21:99")), "{:?}", rep.warnings);
        let file = d.path().join("x.scriptura");
        write(&prep.unwrap(), &file, false).unwrap();
        let s = Store::open(&file).unwrap();
        let g = s.xrefs_at(VerseRef::new(1, 1, 1).id()).unwrap();
        assert_eq!(g.len(), 2);
        assert_eq!(g[0].label, "beginning");
        assert_eq!(g[0].to, [(VerseRef::new(20, 8, 22).id(), VerseRef::new(20, 8, 24).id()), (VerseRef::new(43, 1, 1).id(), VerseRef::new(43, 1, 1).id())]);
        // 장을 넘는 범위, 기준에 없는 절은 빠짐
        assert_eq!(g[1].to, [(VerseRef::new(6, 14, 1).id(), VerseRef::new(6, 21, 45).id())]);
        assert!(s.xrefs_at(VerseRef::new(1, 1, 2).id()).unwrap().is_empty());
    }
}
