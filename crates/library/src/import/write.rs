//! 검증한 내용 → 자료 파일(SQLite).

use super::{Contents, Entry, Intro, Manifest, Media, Note, Prepared, Verse, XrefGroup, FORMAT};
use crate::files::put_in_place;
use crate::kind::Kind;
use crate::markdown::{mentions, plain_text};
use crate::text::{key, lower_chars, parse_markup, plain_lower, words};
use rusqlite::{params, Connection, Transaction};
use scriptura_core::tr;
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::Path;

const TABLES: &str = "
CREATE TABLE meta (k TEXT PRIMARY KEY, v TEXT NOT NULL);
-- seq = 이 자료의 절 ID. anchor..anchor_to = 대응하는 기준 절 ID 범위. plain = 구 검색용(서식 없음, 소문자)
CREATE TABLE verse (
  seq INTEGER PRIMARY KEY, book INTEGER NOT NULL, ch INTEGER NOT NULL, v INTEGER NOT NULL,
  text TEXT NOT NULL, plain TEXT NOT NULL,
  anchor INTEGER NOT NULL, anchor_to INTEGER NOT NULL, map TEXT NOT NULL);
CREATE INDEX verse_anchor ON verse (anchor, anchor_to);
-- 어절 사전(검색 키)과 어절 → 절 목록
CREATE TABLE word (id INTEGER PRIMARY KEY, w TEXT NOT NULL UNIQUE);
CREATE TABLE posting (word INTEGER NOT NULL, verse INTEGER NOT NULL, PRIMARY KEY (word, verse)) WITHOUT ROWID;
-- 원어분석의 단어: 절(seq)마다 n = 0, 1, 2 … 순서. gloss = 대응 번역어 JSON {역본 ID: 낱말}
CREATE TABLE token (
  seq INTEGER NOT NULL, n INTEGER NOT NULL, w TEXT NOT NULL, alt TEXT, lemma TEXT, strong TEXT,
  morph TEXT, morph_text TEXT, gloss TEXT, mark INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (seq, n)) WITHOUT ROWID;
CREATE INDEX token_strong ON token (strong);
-- 사전 항목과 문헌의 글. grp = 문헌의 묶음. aliases = JSON 배열. name = 찾기용 이름(키, 제목, 별칭을 소문자로)
-- ord = 넣은 차례(책 종류는 이 차례로 보인다. 이 칸이 생기기 전에 만든 사전·문헌 파일에는 없다)
CREATE TABLE entry (key TEXT PRIMARY KEY, title TEXT NOT NULL, aliases TEXT NOT NULL, body TEXT NOT NULL,
  grp TEXT NOT NULL DEFAULT '', ord INTEGER NOT NULL DEFAULT 0) WITHOUT ROWID;
CREATE TABLE entry_name (name TEXT NOT NULL, key TEXT NOT NULL, PRIMARY KEY (name, key)) WITHOUT ROWID;
-- 본문의 그림
CREATE TABLE media (name TEXT PRIMARY KEY, mime TEXT NOT NULL, data BLOB NOT NULL);
-- 주석 문단(기준 절 ID 범위)과 책 글(서론, 연구 등)
CREATE TABLE note (id INTEGER PRIMARY KEY, from_id INTEGER NOT NULL, to_id INTEGER NOT NULL,
  label TEXT NOT NULL, title TEXT NOT NULL, body TEXT NOT NULL, author TEXT NOT NULL);
CREATE INDEX note_range ON note (from_id, to_id);
CREATE TABLE intro (book INTEGER NOT NULL, part TEXT NOT NULL, title TEXT NOT NULL, body TEXT NOT NULL,
  author TEXT NOT NULL, PRIMARY KEY (book, part));
-- 참조: 출발 기준 절 from_id 의 묶음(grp, 이름 label) 안에서 ord 번째로 이어지는 기준 절 범위 to_from..to_to
CREATE TABLE xref (from_id INTEGER NOT NULL, grp INTEGER NOT NULL, label TEXT NOT NULL, ord INTEGER NOT NULL,
  to_from INTEGER NOT NULL, to_to INTEGER NOT NULL);
CREATE INDEX xref_from ON xref (from_id, grp, ord);
CREATE INDEX xref_to ON xref (to_from);
-- 성구 색인: 글(src = entry · note · intro)이 언급하는 기준 절 범위. item = entry.key, note.id, intro.rowid
CREATE TABLE cite (from_id INTEGER NOT NULL, to_id INTEGER NOT NULL, src TEXT NOT NULL, item NOT NULL);
CREATE INDEX cite_range ON cite (from_id, to_id);
-- 통합 검색: 글(src = note · intro · entry, item = note.id · intro.rowid · entry.key) 하나가 doc 하나.
-- id 는 보일 순서(주석 문단은 성경 순서, 책 글, 항목은 제목 순). plain = 제목·별칭·본문의 글자만, 소문자(구 검색용)
CREATE TABLE doc (id INTEGER PRIMARY KEY, src TEXT NOT NULL, item TEXT NOT NULL, title TEXT NOT NULL, plain TEXT NOT NULL);
CREATE TABLE dword (id INTEGER PRIMARY KEY, w TEXT NOT NULL UNIQUE);
CREATE TABLE dposting (word INTEGER NOT NULL, doc INTEGER NOT NULL, PRIMARY KEY (word, doc)) WITHOUT ROWID;";

/// 항목의 차례·묶음 색인(서재의 책 목록과 묶음을 본문까지 읽지 않고 찾는다). 다 넣은 뒤에 만들어야 빠르다
const LATE_INDEXES: &str = "CREATE INDEX entry_ord ON entry (ord); CREATE INDEX entry_grp ON entry (grp, ord); ANALYZE;";

/// 자료 파일을 만든다. 이미 있는 파일은 replace 가 참일 때만 바꾼다.
pub fn write(p: &Prepared, path: &Path, replace: bool) -> Result<(), String> {
    if path.exists() && !replace {
        let p = path.display();
        return Err(tr!(ko: "이미 있음: {p} (바꾸려면 --replace)", en: "Already exists: {p} (use --replace to replace it)"));
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| tr!(ko: "폴더를 만들지 못함: {e}", en: "Couldn't create the folder: {e}"))?;
    }
    let tmp = path.with_extension("building");
    let _ = fs::remove_file(&tmp);
    build(p, &tmp).map_err(|e| tr!(ko: "자료 파일을 쓰지 못함: {e}", en: "Couldn't write the data file: {e}"))?;
    put_in_place(&tmp, path).map_err(|e| tr!(ko: "자료 파일을 옮기지 못함(앱이 열고 있으면 닫고 다시): {e}", en: "Couldn't move the data file (if the app has it open, close it and try again): {e}"))
}

fn build(p: &Prepared, tmp: &Path) -> rusqlite::Result<()> {
    let mut conn = Connection::open(tmp)?;
    conn.execute_batch("PRAGMA journal_mode = OFF; PRAGMA synchronous = OFF;")?;
    conn.execute_batch(TABLES)?;
    let tx = conn.transaction()?;
    let Contents { verses, entries, media, notes, intros, xrefs } = &p.contents;
    write_meta(&tx, &p.manifest, p.kind)?;
    write_verses(&tx, verses)?;
    let mut docs = write_entries(&tx, entries, p.kind)?;
    write_media(&tx, media)?;
    docs.extend(write_notes(&tx, notes)?);
    docs.extend(write_intros(&tx, intros)?);
    write_xrefs(&tx, xrefs)?;
    write_docs(&tx, docs)?;
    tx.commit()?;
    conn.execute_batch(LATE_INDEXES)?;
    conn.close().map_err(|(_, e)| e)
}

fn write_meta(tx: &Transaction, m: &Manifest, kind: Kind) -> rusqlite::Result<()> {
    let built = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_default();
    let mut ins = tx.prepare("INSERT INTO meta (k, v) VALUES (?1, ?2)")?;
    for (k, v) in [
        ("format", FORMAT),
        ("id", &m.id),
        ("kind", kind.name()),
        ("title", &m.title),
        ("language", &m.language),
        ("direction", &m.direction),
        ("versification", &m.versification),
        ("morph", &m.morph),
        ("source", &m.source),
        ("license", &m.license),
        ("made", &m.made),
        ("series", &m.series),
        ("series_order", &m.series_order.to_string()),
        ("about", &m.about),
        ("built", &built),
    ] {
        ins.execute([k, v])?;
    }
    Ok(())
}

/// 검색 색인: 어절 사전(번호는 처음 나온 차례)과 어절 → 단위(절이나 글) 목록
#[derive(Default)]
struct WordIndex {
    ids: HashMap<String, i64>,
    units: BTreeSet<(i64, i64)>,
}

impl WordIndex {
    fn add(&mut self, chars: &[char], unit: i64) {
        for (a, b) in words(chars) {
            let next = self.ids.len() as i64 + 1;
            let id = *self.ids.entry(key(&chars[a..b])).or_insert(next);
            self.units.insert((id, unit));
        }
    }

    /// 번호 차례로 넣는다(넣는 차례가 늘 같고, 쪽이 쪼개지지 않아 파일이 작다)
    fn write(self, tx: &Transaction, word: &str, posting: &str) -> rusqlite::Result<()> {
        let mut dictionary: Vec<(String, i64)> = self.ids.into_iter().collect();
        dictionary.sort_unstable_by_key(|(_, id)| *id);
        let mut ins = tx.prepare(&format!("INSERT INTO {word} (id, w) VALUES (?1, ?2)"))?;
        for (w, id) in dictionary {
            ins.execute(params![id, w])?;
        }
        let mut ins = tx.prepare(&format!("INSERT INTO {posting} VALUES (?1, ?2)"))?;
        for (w, unit) in self.units {
            ins.execute([w, unit])?;
        }
        Ok(())
    }
}

fn write_verses(tx: &Transaction, verses: &[Verse]) -> rusqlite::Result<()> {
    let mut ins = tx.prepare(
        "INSERT INTO verse (seq, book, ch, v, text, plain, anchor, anchor_to, map) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
    )?;
    let mut ins_word = tx.prepare(
        "INSERT INTO token (seq, n, w, alt, lemma, strong, morph, morph_text, gloss, mark)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
    )?;
    let mut index = WordIndex::default();
    for v in verses {
        let seq = v.r.id();
        for (n, t) in v.words.iter().enumerate() {
            let gloss = (!t.gloss.is_empty()).then(|| serde_json::to_string(&t.gloss).unwrap_or_default());
            ins_word.execute(params![seq, n as i64, t.w, t.alt, t.lemma, t.strong, t.morph, t.morph_text, gloss, t.mark])?;
        }
        ins.execute(params![
            seq,
            v.r.book,
            v.r.chapter,
            v.r.verse,
            v.text,
            plain_lower(&v.text),
            v.anchor.id(),
            v.anchor_to.id(),
            v.map
        ])?;
        index.add(&parse_markup(&v.text).chars, seq.into());
    }
    index.write(tx, "word", "posting")
}

/// 통합 검색에 넣을 글 하나
struct Doc {
    order: DocOrder,
    src: &'static str,
    item: String,
    title: String,
    /// 색인할 글(제목, 별칭, 본문의 글자만)
    text: String,
}

/// 통합 검색에 보일 글의 순서: (종류: 0 주석 문단 · 1 책 글 · 2 항목, 절 또는 책, 끝 절 또는 서론 먼저, 이름, 원래 순서)
type DocOrder = (u8, u32, u32, String, i64);

/// 글 하나가 언급하는 기준 절들을 성구 색인에 넣는다
fn write_cites(tx: &Transaction, src: &str, item: &dyn rusqlite::ToSql, body: &str) -> rusqlite::Result<()> {
    let mut ins = tx.prepare_cached("INSERT INTO cite (from_id, to_id, src, item) VALUES (?1, ?2, ?3, ?4)")?;
    for (a, b) in mentions(body).0 {
        ins.execute(params![a, b, src, item])?;
    }
    Ok(())
}

fn write_entries(tx: &Transaction, entries: &[Entry], kind: Kind) -> rusqlite::Result<Vec<Doc>> {
    let mut ins = tx.prepare("INSERT INTO entry (key, title, aliases, body, grp, ord) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")?;
    let mut ins_name = tx.prepare("INSERT OR IGNORE INTO entry_name (name, key) VALUES (?1, ?2)")?;
    // 서재의 책은 성구 색인을 만들지 않고, 통합 검색에서도 책의 차례로 보인다
    let book = kind == Kind::Book;
    let mut docs = Vec::with_capacity(entries.len());
    for (n, e) in entries.iter().enumerate() {
        let n = n as i64;
        let aliases = serde_json::to_string(&e.aliases).unwrap_or_else(|_| "[]".into());
        ins.execute(params![e.key, e.title, aliases, e.body, e.group, n])?;
        if !book {
            write_cites(tx, "entry", &e.key, &e.body)?;
        }
        for name in [&e.key, &e.title].into_iter().chain(&e.aliases) {
            ins_name.execute(params![name.trim().to_lowercase(), e.key])?;
        }
        docs.push(Doc {
            order: if book { (2, 0, 0, String::new(), n) } else { (2, 0, 0, format!("{}\u{0}{}", e.title, e.key), 0) },
            src: "entry",
            item: e.key.clone(),
            title: e.title.clone(),
            text: format!("{}\n{}\n{}", e.title, e.aliases.join(" "), plain_text(&e.body)),
        });
    }
    Ok(docs)
}

fn write_media(tx: &Transaction, media: &[Media]) -> rusqlite::Result<()> {
    let mut ins = tx.prepare("INSERT INTO media (name, mime, data) VALUES (?1, ?2, ?3)")?;
    for m in media {
        let data = fs::read(&m.path).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        ins.execute(params![m.name, m.mime, data])?;
    }
    Ok(())
}

fn write_notes(tx: &Transaction, notes: &[Note]) -> rusqlite::Result<Vec<Doc>> {
    let mut ins = tx.prepare("INSERT INTO note (from_id, to_id, label, title, body, author) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")?;
    let mut docs = Vec::with_capacity(notes.len());
    for x in notes {
        let id = ins.insert(params![x.from, x.to, x.label, x.title, x.body, x.author])?;
        write_cites(tx, "note", &id, &x.body)?;
        docs.push(Doc {
            order: (0, x.from, x.to, String::new(), id),
            src: "note",
            item: id.to_string(),
            title: x.title.clone(),
            text: format!("{}\n{}", x.title, plain_text(&x.body)),
        });
    }
    Ok(docs)
}

fn write_intros(tx: &Transaction, intros: &[Intro]) -> rusqlite::Result<Vec<Doc>> {
    let mut ins = tx.prepare("INSERT INTO intro (book, part, title, body, author) VALUES (?1, ?2, ?3, ?4, ?5)")?;
    let mut docs = Vec::with_capacity(intros.len());
    for x in intros {
        let id = ins.insert(params![x.book, x.part, x.title, x.body, x.author])?;
        write_cites(tx, "intro", &id, &x.body)?;
        docs.push(Doc {
            order: (1, x.book.into(), (x.part != "서론").into(), x.part.clone(), 0),
            src: "intro",
            item: id.to_string(),
            title: x.title.clone(),
            text: format!("{}\n{}", x.title, plain_text(&x.body)),
        });
    }
    Ok(docs)
}

fn write_xrefs(tx: &Transaction, xrefs: &[XrefGroup]) -> rusqlite::Result<()> {
    let mut ins = tx.prepare("INSERT INTO xref (from_id, grp, label, ord, to_from, to_to) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")?;
    for (g, x) in xrefs.iter().enumerate() {
        for (o, (a, b)) in x.to.iter().enumerate() {
            ins.execute(params![x.from, g as i64, x.label, o as i64, a, b])?;
        }
    }
    Ok(())
}

/// 통합 검색의 글과 색인. 글 번호는 보일 순서다
fn write_docs(tx: &Transaction, mut docs: Vec<Doc>) -> rusqlite::Result<()> {
    docs.sort_by(|a, b| a.order.cmp(&b.order));
    let mut ins = tx.prepare("INSERT INTO doc (id, src, item, title, plain) VALUES (?1, ?2, ?3, ?4, ?5)")?;
    let mut index = WordIndex::default();
    for (n, d) in docs.iter().enumerate() {
        let id = n as i64 + 1;
        let chars: Vec<char> = d.text.chars().collect();
        let plain: String = lower_chars(&chars).into_iter().collect();
        ins.execute(params![id, d.src, d.item, d.title, plain])?;
        index.add(&chars, id);
    }
    index.write(tx, "dword", "dposting")
}
