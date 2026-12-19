//! 연구 노트: 사용자가 쓰는 데이터. 자료 서가와 따로 SQLite 파일 하나에 두고, 서재 설정도 여기 둔다.
//!
//! 대상(target)마다 노트 하나. 글을 모두 지우면 노트가 없어진다.
//!   verse:<기준 절 ID>    절           verse:43003016
//!   strong:<Strong 번호>  원어 낱말     strong:G26 (Strong 사전 항목도 여기에 붙는다)
//!   item:<자료 ID>/<키>   자료 항목     item:dicpic/dp0002
//!
//! 노트 글에서 읽는 것
//!   성구: cite 의 문법. note_cite 표에 넣어 "이 절을 언급한 글"에 나온다.
//!   태그: 줄 처음이나 띄어쓰기 뒤의 `#낱말`(글자·숫자·_, 숫자뿐인 것은 아님). "# 제목"은 태그가 아니다.
//!
//! 형식: 2 = note_cite, 3 = 자료 모음 표, 4 = reading_plan(뺀 기능이지만 표와 내용은 지우지 않는다).

use crate::files::{beside, sync, write_atomic};
use crate::markdown::mentions;
use crate::text::{clip, is_strong, strong_base};
use scriptura_core::{span_label, tr, VerseRef};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// 사용자 데이터 형식. 바꿀 때는 이 값을 올리고 Notes::upgrade 에 그 단계를 더한다
const SCHEMA: u32 = 4;

/// 노트 글 속 성구. 노트를 쓸 때 다시 만든다
const CITE_TABLES: &str = "
CREATE TABLE IF NOT EXISTS note_cite (target TEXT NOT NULL, from_id INTEGER NOT NULL, to_id INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS note_cite_range ON note_cite (from_id, to_id);
CREATE INDEX IF NOT EXISTS note_cite_target ON note_cite (target);";

const TABLES: &str = "
CREATE TABLE IF NOT EXISTS meta (k TEXT PRIMARY KEY, v TEXT NOT NULL);
-- anchor = 절 노트의 기준 절 ID(장마다 노트 표시를 찾을 때). 다른 노트는 NULL
CREATE TABLE IF NOT EXISTS note (
  target TEXT PRIMARY KEY, label TEXT NOT NULL, body TEXT NOT NULL,
  anchor INTEGER, created INTEGER NOT NULL, updated INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS note_anchor ON note (anchor);
CREATE INDEX IF NOT EXISTS note_updated ON note (updated);
-- 설정(자료 서가의 순서와 끈 자료 등). v = JSON
CREATE TABLE IF NOT EXISTS setting (k TEXT PRIMARY KEY, v TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS note_cite (target TEXT NOT NULL, from_id INTEGER NOT NULL, to_id INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS note_cite_range ON note_cite (from_id, to_id);
CREATE INDEX IF NOT EXISTS note_cite_target ON note_cite (target);
-- 자료 모음과 그 조각(data = 조각 JSON, ord = 차례)
CREATE TABLE IF NOT EXISTS collection (id INTEGER PRIMARY KEY, title TEXT NOT NULL, created INTEGER NOT NULL, updated INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS collection_item (id INTEGER PRIMARY KEY, collection INTEGER NOT NULL, ord INTEGER NOT NULL,
  data TEXT NOT NULL, added INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS collection_item_c ON collection_item (collection, ord);
-- 읽기 계획(뺀 기능. 형식 4 파일과 같게 표만 둔다)
CREATE TABLE IF NOT EXISTS reading_plan (id INTEGER PRIMARY KEY, title TEXT NOT NULL, books TEXT NOT NULL,
  portions TEXT NOT NULL, done INTEGER NOT NULL DEFAULT 0, created INTEGER NOT NULL, updated INTEGER NOT NULL);";

/// 노트 글의 태그(소문자, 겹치면 하나, 글자 순)
pub fn tags_of(body: &str) -> Vec<String> {
    let cs: Vec<char> = body.chars().collect();
    let mut out = BTreeSet::new();
    for i in 0..cs.len() {
        if cs[i] != '#' || (i > 0 && !cs[i - 1].is_whitespace()) {
            continue;
        }
        let t: String = cs[i + 1..].iter().take_while(|c| c.is_alphanumeric() || **c == '_').collect();
        if !t.is_empty() && !t.chars().all(|c| c.is_ascii_digit()) {
            out.insert(t.to_lowercase());
        }
    }
    out.into_iter().collect()
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct NoteCite {
    pub from: u32,
    pub to: u32,
    pub label: String,
}

/// 노트 글 속 성구들(성경 순서, 겹치면 하나)
pub fn cites_of(body: &str) -> Vec<NoteCite> {
    mentions(body).0.into_iter().map(|(from, to)| NoteCite { from, to, label: span_label(from, to) }).collect()
}

/// 마크다운 내보내기에서 글 속 제목(#)을 글 머리(###) 아래로 내린다(자료 모음도 쓴다)
pub fn demote(body: &str) -> String {
    body.lines()
        .map(|l| {
            let n = l.chars().take_while(|c| *c == '#').count();
            if n > 0 && l[n..].starts_with(' ') {
                format!("{}{}", "#".repeat((n + 3).min(6)), &l[n..])
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
pub const PREVIEW: usize = 80;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct NoteRec {
    pub target: String,
    /// 대상 이름(예: "요 3:16", "G26 ἀγάπη", "백향목 · 성경 그림사전")
    pub label: String,
    pub body: String,
    /// 1970년부터 밀리초
    pub created: i64,
    pub updated: i64,
    /// 글에서 읽은 태그와 성구(읽을 때 채운다)
    pub tags: Vec<String>,
    pub cites: Vec<NoteCite>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct NoteLine {
    pub target: String,
    pub label: String,
    pub preview: String,
    pub updated: i64,
}

/// 화면에 보일 노트 이름: 절 노트는 그 절의 표기(화면 언어), 나머지는 저장된 이름
fn shown_label(target: &str, stored: String) -> String {
    match target.strip_prefix("verse:").and_then(|id| id.parse::<u32>().ok()) {
        Some(a) => span_label(a, a),
        None => stored,
    }
}

/// 대상 표기를 확인한다. 절이면 기준 절 ID 를 함께 준다.
pub fn check_target(target: &str) -> Result<Option<u32>, String> {
    let bad = || tr!(ko: "알 수 없는 노트 대상: '{target}'", en: "Unknown note target: '{target}'");
    if let Some(id) = target.strip_prefix("verse:") {
        let r = id.parse::<u32>().ok().and_then(VerseRef::from_id).ok_or_else(bad)?;
        return if r.in_basis() && r.id().to_string() == id { Ok(Some(r.id())) } else { Err(bad()) };
    }
    if let Some(s) = target.strip_prefix("strong:") {
        return if is_strong(s) { Ok(None) } else { Err(bad()) };
    }
    if let Some((id, key)) = target.strip_prefix("item:").and_then(|s| s.split_once('/')) {
        let ok = !id.is_empty() && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()) && !key.trim().is_empty();
        return if ok { Ok(None) } else { Err(bad()) };
    }
    Err(bad())
}

/// 파일 이름과 기록에 쓰는 지금 UTC 시각 "2026-12-04-0930-15"
pub fn utc_stamp() -> String {
    stamp_of(now() / 1000)
}

fn stamp_of(secs: i64) -> String {
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // 1970-01-01부터 날 수 → 그레고리력 날짜(Howard Hinnant의 civil_from_days)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}-{:02}{:02}-{:02}", rest / 3600, rest % 3600 / 60, rest % 60)
}

pub(crate) fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// rusqlite 오류를 화면에 보일 우리말로(원래 글은 기록에)
pub(crate) fn bad(e: rusqlite::Error) -> String {
    crate::log_error(&e.to_string());
    crate::db_message(&e)
}

pub struct Notes {
    pub path: PathBuf,
    pub(crate) conn: Connection,
}

impl Notes {
    /// 사용자 데이터 파일을 연다(없으면 만든다). 옛 형식이면 백업을 하나 만든 뒤 새 형식으로 올린다
    pub fn open(path: &Path) -> Result<Notes, String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| tr!(ko: "폴더를 만들지 못함: {e}", en: "Couldn't create the folder: {e}"))?;
        }
        let p = path.display();
        let conn = Connection::open(path).map_err(|e| tr!(ko: "{p}: 열지 못함 ({e})", en: "{p}: couldn't open ({e})"))?;
        // 다른 연결이 쓰는 중이면 곧바로 실패하지 않고 기다린다
        conn.busy_timeout(std::time::Duration::from_secs(5)).map_err(bad)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = FULL;
             CREATE TABLE IF NOT EXISTS meta (k TEXT PRIMARY KEY, v TEXT NOT NULL);",
        )
        .map_err(|e| tr!(ko: "{p}: 사용자 데이터 파일이 아님 ({e})", en: "{p}: not a user data file ({e})"))?;
        // 손상된 파일에 더 쓰지 않는다: 열지 않고 백업에서 되살리게 한다
        let health = quick_check(&conn).map_err(|e| tr!(ko: "{p}: 사용자 데이터 파일이 아님 ({e})", en: "{p}: not a user data file ({e})"))?;
        if health != "ok" {
            return Err(tr!(
                ko: "{p}: 노트 파일이 손상됐어요({health}). 설정 → 보관과 백업에서 백업을 되살려 주세요.",
                en: "{p}: the notes file is damaged ({health}). Restore a backup in Settings → Keep and back up."
            ));
        }
        let schema: Option<String> =
            conn.query_row("SELECT v FROM meta WHERE k = 'schema'", [], |r| r.get(0)).optional().map_err(bad)?;
        let notes = Notes { path: path.to_path_buf(), conn };
        let Some(schema) = schema else {
            notes.create().map_err(|e| tr!(ko: "{p}: 사용자 데이터 파일을 만들지 못함 ({e})", en: "{p}: couldn't create the user data file ({e})"))?;
            return Ok(notes);
        };
        let v: u32 = schema.parse().map_err(|_| tr!(ko: "{p}: 알 수 없는 사용자 데이터 형식({schema})", en: "{p}: unknown user data format ({schema})"))?;
        if v > SCHEMA {
            return Err(tr!(ko: "{p}: 이 앱보다 새 형식의 사용자 데이터({v})", en: "{p}: user data from a newer version of the app ({v})"));
        }
        if v < SCHEMA {
            notes.backup_before_upgrade(v)?;
            notes.upgrade(v).map_err(|e| tr!(ko: "{p}: 사용자 데이터를 새 형식으로 올리지 못함 ({e})", en: "{p}: couldn't upgrade the user data ({e})"))?;
        }
        Ok(notes)
    }

    fn create(&self) -> rusqlite::Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute_batch(TABLES)?;
        tx.execute("INSERT INTO meta (k, v) VALUES ('schema', ?1)", [SCHEMA.to_string()])?;
        tx.commit()
    }

    /// 형식을 올리기 전 백업(보관 폴더, 안 되면 이 파일 옆). 둘 다 못 하면 올리지 않는다.
    /// 자동 백업(20개만 남긴다)에 들지 않는 이름이라 지워지지 않는다
    fn backup_before_upgrade(&self, from: u32) -> Result<(), String> {
        let name = format!("Scriptura-노트-형식{from}-올리기전-{}.db", utc_stamp());
        let first = self.backup_dir().join(&name);
        let Err(e1) = self.backup_to(&first) else { return Ok(()) };
        let beside = self.path.with_file_name(&name);
        self.backup_to(&beside)
            .map_err(|e2| tr!(ko: "사용자 데이터를 새 형식으로 올리기 전에 백업하지 못해서 올리지 않았어요. ({e1}; {e2})", en: "Couldn't back up the user data before upgrading it, so it wasn't upgraded. ({e1}; {e2})"))
    }

    /// 형식 from → 지금 형식, 한 트랜잭션. 형식을 바꿀 때는 SCHEMA를 올리고 아래에 단계를 더한다.
    /// 단계가 늘 자리라 match 로 둔다
    #[allow(clippy::single_match)]
    fn upgrade(&self, from: u32) -> rusqlite::Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        for v in from..SCHEMA {
            match v {
                // 1 → 2: 노트 글 속 성구 색인을 만든다
                1 => {
                    tx.execute_batch(CITE_TABLES)?;
                    let all: Vec<(String, String)> =
                        tx.prepare("SELECT target, body FROM note")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
                    for (target, body) in all {
                        index_cites(&tx, &target, &body)?;
                    }
                }
                // 2 → 3, 3 → 4: 새 표만 더했다(아래 TABLES가 만든다)
                _ => {}
            }
        }
        // 옛 형식에 없던 표(설정, 모음, 읽기 계획 등)를 만든다. 있는 표는 그대로 둔다
        tx.execute_batch(TABLES)?;
        tx.execute("UPDATE meta SET v = ?1 WHERE k = 'schema'", [SCHEMA.to_string()])?;
        tx.commit()
    }

    pub fn get(&self, target: &str) -> rusqlite::Result<Option<NoteRec>> {
        self.conn
            .prepare_cached("SELECT target, label, body, created, updated FROM note WHERE target = ?1")?
            .query_row([target], |r| {
                let body: String = r.get(2)?;
                let target: String = r.get(0)?;
                Ok(NoteRec {
                    label: shown_label(&target, r.get(1)?),
                    target,
                    tags: tags_of(&body),
                    cites: cites_of(&body),
                    body,
                    created: r.get(3)?,
                    updated: r.get(4)?,
                })
            })
            .optional()
    }

    /// 노트를 쓴다. 글이 비면(공백뿐이면) 지운다. 절 노트의 이름은 여기서 정한다.
    pub fn save(&self, target: &str, label: &str, body: &str) -> Result<Option<NoteRec>, String> {
        let anchor = check_target(target)?;
        let tx = self.conn.unchecked_transaction().map_err(bad)?;
        if body.trim().is_empty() {
            tx.execute("DELETE FROM note WHERE target = ?1", [target]).map_err(bad)?;
            index_cites(&tx, target, "").map_err(bad)?;
            tx.commit().map_err(bad)?;
            return Ok(None);
        }
        let label = match anchor {
            Some(a) => span_label(a, a),
            None if label.trim().is_empty() => target.to_string(),
            None => label.trim().to_string(),
        };
        let t = now();
        tx.execute(
            "INSERT INTO note (target, label, body, anchor, created, updated) VALUES (?1, ?2, ?3, ?4, ?5, ?5)
             ON CONFLICT (target) DO UPDATE SET label = ?2, body = ?3, updated = max(?5, updated + 1)",
            params![target, label, body, anchor, t],
        )
        .map_err(bad)?;
        index_cites(&tx, target, body).map_err(bad)?;
        tx.commit().map_err(bad)?;
        self.get(target).map_err(bad)
    }

    /// 노트 목록(최근에 고친 것부터). query 의 `#태그`는 그 태그가 모두 있는 노트만,
    /// 나머지 글은 이름이나 글에 그 글자가 든 노트만(대소문자 무시)
    pub fn list(&self, query: &str) -> rusqlite::Result<Vec<NoteLine>> {
        let mut want_tags = Vec::new();
        let mut words = Vec::new();
        for w in query.split_whitespace() {
            match w.strip_prefix('#').filter(|t| !t.is_empty()) {
                Some(t) => want_tags.push(t.to_lowercase()),
                None => words.push(w),
            }
        }
        let q = words.join(" ").to_lowercase();
        // 글자 비교는 여기서 한다: SQLite 의 lower() 는 영문자만 바꿔서 그리스어 대문자(Ἀγάπη)가 맞지 않는다
        let mut st = self.conn.prepare_cached("SELECT target, label, body, updated FROM note ORDER BY updated DESC, target")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get(3)?)))?;
        let mut out = Vec::new();
        for row in rows {
            let (target, label, body, updated) = row?;
            let label = shown_label(&target, label);
            if !q.is_empty() && !label.to_lowercase().contains(&q) && !body.to_lowercase().contains(&q) {
                continue;
            }
            if !want_tags.is_empty() {
                let have = tags_of(&body);
                if !want_tags.iter().all(|t| have.contains(t)) {
                    continue;
                }
            }
            out.push(NoteLine { target, label, preview: clip(&body, PREVIEW), updated });
        }
        Ok(out)
    }

    pub fn count(&self) -> rusqlite::Result<usize> {
        self.conn.query_row("SELECT count(*) FROM note", [], |r| r.get::<_, i64>(0)).map(|n| n as usize)
    }

    /// 모든 태그와 쓰인 노트 수(많은 순, 같으면 글자 순)
    pub fn tags(&self) -> rusqlite::Result<Vec<(String, usize)>> {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut st = self.conn.prepare_cached("SELECT body FROM note")?;
        for body in st.query_map([], |r| r.get::<_, String>(0))? {
            for t in tags_of(&body?) {
                *counts.entry(t).or_default() += 1;
            }
        }
        let mut v: Vec<_> = counts.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        Ok(v)
    }

    /// 기준 절 하나를 글에서 언급한 노트들(그 절 자신의 노트는 뺀다, 최근 것부터)
    pub fn mentioning(&self, anchor: u32) -> rusqlite::Result<Vec<NoteLine>> {
        let mut st = self.conn.prepare_cached(
            "SELECT target, label, body, updated FROM note
             WHERE target IN (SELECT target FROM note_cite WHERE from_id BETWEEN ?2 AND ?1 AND to_id >= ?1)
               AND target <> 'verse:' || ?1
             ORDER BY updated DESC, target",
        )?;
        let rows = st.query_map([anchor, VerseRef::book_floor(anchor)], |r| {
            let body: String = r.get(2)?;
            let target: String = r.get(0)?;
            Ok(NoteLine { label: shown_label(&target, r.get(1)?), target, preview: clip(&body, PREVIEW), updated: r.get(3)? })
        })?;
        rows.collect()
    }

    /// 모든 노트를 마크다운 한 편으로: 절 노트(성경 순서), 원어 단어 노트(번호 순), 자료 항목 노트(이름 순).
    /// heading = 맨 위 줄 아래에 붙일 설명(내보낸 때 등). 돌려주는 값 = (글, 노트 수)
    pub fn export_markdown(&self, heading: &str) -> rusqlite::Result<(String, usize)> {
        let mut st = self.conn.prepare_cached("SELECT target, label, body, anchor FROM note")?;
        let rows: Vec<(String, String, String, Option<u32>)> =
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
        let n = rows.len();
        let mut verses: Vec<_> = rows.iter().filter(|r| r.3.is_some()).collect();
        verses.sort_by_key(|r| r.3);
        let mut strongs: Vec<_> = rows.iter().filter(|r| r.0.starts_with("strong:")).collect();
        strongs.sort_by_key(|r| strong_order(r.0.trim_start_matches("strong:")));
        let mut items: Vec<_> = rows.iter().filter(|r| r.0.starts_with("item:")).collect();
        items.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));

        let mut out = tr!(ko: "# Scriptura 연구 노트\n\n{heading} · 노트 {n}개\n", en: "# Scriptura study notes\n\n{heading} · {n} notes\n");
        let titles = [
            tr!(ko: "성경 구절", en: "Bible verses"),
            tr!(ko: "원어 단어", en: "Original words"),
            tr!(ko: "자료 항목", en: "Library entries"),
        ];
        for (title, list) in titles.iter().zip([verses, strongs, items]) {
            if list.is_empty() {
                continue;
            }
            out.push_str(&format!("\n## {title}\n"));
            for (target, label, body, _) in list {
                let label = shown_label(target, label.clone());
                out.push_str(&format!("\n### {label}\n\n{}\n", demote(body.trim_end())));
            }
        }
        Ok((out, n))
    }

    pub fn backup_dir(&self) -> PathBuf {
        self.keep_dir().join("백업")
    }

    /// 보관 폴더는 앱 데이터 폴더 밖이 기본이다: Windows 를 다시 깔면 앱 데이터 폴더가 지워진다
    pub fn keep_dir(&self) -> PathBuf {
        keep_dir_from(self.setting("keep_dir").ok().flatten())
    }

    /// 사용자 데이터를 파일 하나로 백업한다(열려 있는 동안에도 온전한 사본). 있는 파일에는 쓰지 않는다.
    /// `.part` 에 만들어 온전한지 본 뒤 이름을 바꾼다: 도중에 멈춘 조각이 백업으로 보이지 않게
    pub fn backup_to(&self, file: &Path) -> Result<(), String> {
        if file.exists() {
            let f = file.display();
            return Err(tr!(ko: "{f}: 이미 있어요", en: "{f}: already exists"));
        }
        if let Some(dir) = file.parent() {
            let d = dir.display();
            std::fs::create_dir_all(dir).map_err(|e| tr!(ko: "{d}: 폴더를 만들지 못했어요 ({e})", en: "{d}: couldn't create the folder ({e})"))?;
        }
        let f = file.display();
        let failed = |e: &dyn std::fmt::Display| tr!(ko: "{f}: 백업하지 못했어요 ({e})", en: "{f}: couldn't back up ({e})");
        let part = beside(file, ".part");
        // 지난번에 멈춘 조각(VACUUM INTO 는 있는 파일에 쓰지 않는다)
        let _ = std::fs::remove_file(&part);
        let done = self
            .conn
            .execute("VACUUM INTO ?1", [part.to_string_lossy()])
            .map_err(|e| failed(&e))
            .and_then(|_| check_user_file(&part).map_err(|e| failed(&e)))
            .and_then(|_| std::fs::rename(&part, file).map_err(|e| failed(&e)));
        if done.is_err() {
            let _ = std::fs::remove_file(&part);
        }
        done
    }

    pub fn setting(&self, k: &str) -> rusqlite::Result<Option<String>> {
        self.conn.prepare_cached("SELECT v FROM setting WHERE k = ?1")?.query_row([k], |r| r.get(0)).optional()
    }

    pub fn set_setting(&self, k: &str, v: &str) -> rusqlite::Result<()> {
        self.conn.execute("INSERT INTO setting (k, v) VALUES (?1, ?2) ON CONFLICT (k) DO UPDATE SET v = ?2", [k, v])?;
        Ok(())
    }

    pub fn item_keys(&self, id: &str) -> rusqlite::Result<Vec<String>> {
        let prefix = format!("item:{id}/");
        let mut st = self.conn.prepare_cached("SELECT target FROM note WHERE substr(target, 1, length(?1)) = ?1 ORDER BY target")?;
        let rows = st.query_map([&prefix], |r| r.get::<_, String>(0))?;
        rows.map(|t| t.map(|t| t[prefix.len()..].to_string())).collect()
    }

    pub fn verses(&self, book: u8, chapter: u16) -> rusqlite::Result<Vec<u16>> {
        let lo = VerseRef::new(book, chapter, 0).id();
        let hi = VerseRef::chapter_span(book, chapter).1;
        let mut st = self.conn.prepare_cached("SELECT anchor FROM note WHERE anchor BETWEEN ?1 AND ?2 ORDER BY anchor")?;
        let rows = st.query_map([lo, hi], |r| r.get::<_, u32>(0).map(|a| (a % 1000) as u16))?;
        rows.collect()
    }
}

/// 원어 단어 노트의 차례: 히브리어(H) 먼저, 번호 순, 세분 글자 순(H1254 → H1254A → H1255)
fn strong_order(strong: &str) -> (bool, u32, &str) {
    let base = strong_base(strong).unwrap_or(strong);
    let number = base.get(1..).and_then(|n| n.parse().ok()).unwrap_or(0);
    (!strong.starts_with('H'), number, &strong[base.len()..])
}

/// 노트 하나의 성구 색인을 다시 만든다(글이 비면 지우기만)
fn index_cites(conn: &Connection, target: &str, body: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM note_cite WHERE target = ?1", [target])?;
    let mut ins = conn.prepare_cached("INSERT INTO note_cite (target, from_id, to_id) VALUES (?1, ?2, ?3)")?;
    for c in cites_of(body) {
        ins.execute(params![target, c.from, c.to])?;
    }
    Ok(())
}

/// 보관 폴더: SCRIPTURA_KEEP(시험용), 설정 "keep_dir"(노트 파일을 열지 못했으면 None), 문서 폴더/Scriptura 의 차례
pub fn keep_dir_from(setting: Option<String>) -> PathBuf {
    if let Ok(p) = std::env::var("SCRIPTURA_KEEP") {
        return PathBuf::from(p);
    }
    setting
        .filter(|d| !d.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| dirs::document_dir().unwrap_or_else(|| PathBuf::from(".")).join("Scriptura"))
}

/// 보관 폴더 설정의 사본(노트 파일 옆). 노트 파일을 열지 못했을 때만 읽는다
fn keep_dir_note(user: &Path) -> PathBuf {
    user.with_file_name("keep-dir.txt")
}

/// 보관 폴더 설정을 노트 파일 옆에도 적는다(기본 폴더면 빈 글). 같으면 쓰지 않는다
pub fn remember_keep_dir(user: &Path, setting: &str) -> std::io::Result<()> {
    let file = keep_dir_note(user);
    if std::fs::read_to_string(&file).unwrap_or_default() == setting {
        return Ok(());
    }
    write_atomic(&file, setting.as_bytes())
}

pub fn remembered_keep_dir(user: &Path) -> Option<String> {
    std::fs::read_to_string(keep_dir_note(user)).ok()
}

fn quick_check(conn: &Connection) -> rusqlite::Result<String> {
    conn.query_row("PRAGMA quick_check", [], |r| r.get(0))
}

/// 되살릴 사본이 열 수 있는 온전한 사용자 데이터인지 본다. 돌려주는 값 = 노트 수.
/// 백업 자체가 아닌 사본을 연다(WAL 곁 파일이 생길 수 있다)
pub fn check_user_file(path: &Path) -> Result<i64, String> {
    let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(|e| tr!(ko: "백업 파일을 열지 못했어요 ({e})", en: "Couldn't open the backup file ({e})"))?;
    let not_user = |e: rusqlite::Error| tr!(ko: "사용자 데이터 파일이 아니에요 ({e})", en: "It's not a user data file ({e})");
    let health = quick_check(&conn).map_err(not_user)?;
    if health != "ok" {
        return Err(tr!(ko: "백업 파일이 손상됐어요({health}).", en: "The backup file is damaged ({health})."));
    }
    let schema: Option<String> = conn
        .query_row("SELECT v FROM meta WHERE k = 'schema'", [], |r| r.get(0))
        .optional()
        .map_err(not_user)?;
    match schema.as_deref().and_then(|s| s.parse::<u32>().ok()) {
        Some(v) if v <= SCHEMA => {}
        Some(v) => return Err(tr!(ko: "이 앱보다 새 형식({v})의 백업이에요.", en: "This backup is from a newer version of the app ({v}).")),
        None => return Err(tr!(ko: "사용자 데이터 파일이 아니에요(형식 표시가 없어요).", en: "It's not a user data file (no format mark).")),
    }
    conn.query_row("SELECT count(*) FROM note", [], |r| r.get(0)).map_err(|e| tr!(ko: "노트 표를 읽지 못했어요 ({e})", en: "Couldn't read the notes table ({e})"))
}

/// 사용자 데이터 파일 자리에 사본(check_user_file 로 본 것)을 놓는다. 연 연결이 없어야 한다.
/// 옛 파일의 WAL 은 지운다
pub fn replace_user_file(user: &Path, copy: &Path) -> Result<(), String> {
    // 사본이 디스크에 다 쓰인 뒤에 바꾼다(바꾼 직후 전원이 나가도 빈 파일이 남지 않게)
    sync(copy).map_err(|e| {
        let p = copy.display();
        tr!(ko: "{p}: 쓰지 못했어요 ({e})", en: "{p}: couldn't write ({e})")
    })?;
    for ext in ["-wal", "-shm"] {
        let side = beside(user, ext);
        if side.exists() {
            let p = side.display();
            std::fs::remove_file(&side).map_err(|e| tr!(ko: "{p}: 지우지 못했어요 ({e})", en: "{p}: couldn't delete ({e})"))?;
        }
    }
    let p = user.display();
    std::fs::rename(copy, user).map_err(|e| tr!(ko: "{p}: 바꾸지 못했어요 ({e})", en: "{p}: couldn't replace ({e})"))
}

/// SCRIPTURA_USER 가 있으면 그것, 없으면 사용자 데이터 폴더/app.scriptura.desktop/user.db
pub fn user_file() -> PathBuf {
    if let Ok(p) = std::env::var("SCRIPTURA_USER") {
        return PathBuf::from(p);
    }
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("app.scriptura.desktop").join("user.db")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> (tempfile::TempDir, Notes) {
        let dir = tempfile::tempdir().unwrap();
        let n = Notes::open(&dir.path().join("user.db")).unwrap();
        (dir, n)
    }

    #[test]
    fn 대상_표기() {
        assert_eq!(check_target("verse:43003016"), Ok(Some(43003016)));
        assert!(check_target("verse:43003099").is_err());
        assert!(check_target("verse:043003016").is_err());
        assert!(check_target("verse:43003000").is_err());
        assert!(check_target("strong:G26").is_ok());
        assert!(check_target("strong:G026").is_err() && check_target("strong:X1").is_err());
        assert!(check_target("item:dicpic/dp0002").is_ok());
        assert!(check_target("item:Dic/1").is_err() && check_target("item:dic/ ").is_err());
        assert!(check_target("note:1").is_err());
    }

    #[test]
    fn 태그() {
        assert_eq!(tags_of("#기도 와 #Love\n#기도, 끝#아님 # 제목 ##둘 #3 #3장 #a_b"), ["3장", "a_b", "love", "기도"]);
        assert!(tags_of("C# 언어 ## 제목").is_empty());
    }

    #[test]
    fn 성구_태그_내보내기_백업() {
        let (dir, n) = temp();
        let r = n.save("strong:G26", "G26 ἀγάπη", "## 쓰임\n요 3:16; 요일 4:8-10 #사랑 #요한").unwrap().unwrap();
        assert_eq!(r.tags, ["사랑", "요한"]);
        assert_eq!(r.cites.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(), ["요 3:16", "요일 4:8-10"]);
        n.save("verse:43003016", "", "롬 5:8 과 같이 #사랑").unwrap();
        n.save("item:yehwa/yh1", "예화", "요한복음 3장 16절 이야기").unwrap();
        // 절을 언급한 노트: 그 절 자신의 노트는 빼고, 범위 안의 절도 걸린다
        let m = |a| n.mentioning(a).unwrap().into_iter().map(|l| l.target).collect::<Vec<_>>();
        assert_eq!(m(43003016), ["item:yehwa/yh1", "strong:G26"]);
        assert_eq!(m(62004009), ["strong:G26"]);
        assert_eq!(m(45005008), ["verse:43003016"]);
        assert!(m(43003017).is_empty());
        n.save("item:yehwa/yh1", "예화", "이야기만").unwrap();
        assert_eq!(m(43003016), ["strong:G26"]);
        n.save("strong:G26", "", " ").unwrap();
        assert!(m(62004009).is_empty());
        n.save("strong:G26", "G26 ἀγάπη", "## 쓰임\n요 3:16 #사랑").unwrap();
        let l = |q: &str| n.list(q).unwrap().into_iter().map(|l| l.target).collect::<Vec<_>>();
        assert_eq!(l("#사랑"), ["strong:G26", "verse:43003016"]);
        assert_eq!(l("#사랑 롬"), ["verse:43003016"]);
        assert!(l("#요한").is_empty());
        assert_eq!(n.tags().unwrap(), [("사랑".to_string(), 2)]);
        // 마크다운: 절, 단어, 항목 차례. 노트 글의 제목은 아래 단계로
        let (md, count) = n.export_markdown("2026-12-01").unwrap();
        assert_eq!(count, 3);
        let at = |s: &str| md.find(s).unwrap_or_else(|| panic!("{s} 없음:\n{md}"));
        assert!(at("## 성경 구절") < at("### 요 3:16") && at("### 요 3:16") < at("## 원어 단어"));
        assert!(at("### G26 ἀγάπη") < at("## 자료 항목") && at("## 자료 항목") < at("### 예화"));
        assert!(md.contains("\n##### 쓰임\n"), "{md}");
        // 백업: 온전한 사본이고, 있는 파일에는 쓰지 않는다
        let file = dir.path().join("백업").join("b.db");
        n.backup_to(&file).unwrap();
        assert!(n.backup_to(&file).is_err());
        let copy = Notes::open(&file).unwrap();
        assert_eq!(copy.get("strong:G26").unwrap().unwrap().body, "## 쓰임\n요 3:16 #사랑");
        drop((n, copy));
    }

    /// 멈춘 백업의 조각은 백업 이름으로 남지 않고 다음 백업을 막지도 않는다. 온전하지 않은 사본은 백업으로 두지 않는다
    #[test]
    fn backup_appears_only_when_whole() {
        let (dir, n) = temp();
        n.save("verse:43003016", "", "사랑").unwrap();
        let file = dir.path().join("b.db");
        let part = beside(&file, ".part");
        std::fs::write(&part, "").unwrap();
        n.backup_to(&file).unwrap();
        assert!(!part.exists());
        assert_eq!(check_user_file(&file), Ok(1));
        n.conn.execute("DELETE FROM meta WHERE k = 'schema'", []).unwrap();
        let broken = dir.path().join("c.db");
        assert!(n.backup_to(&broken).is_err());
        assert!(!broken.exists() && !beside(&broken, ".part").exists());
        drop(n);
    }

    #[test]
    fn strong_notes_export_in_number_order() {
        let (_dir, n) = temp();
        for s in ["G26", "H1255", "H1254B", "H7225", "H1254", "H430", "H1254A", "G3056"] {
            n.save(&format!("strong:{s}"), s, "글").unwrap();
        }
        let (md, _) = n.export_markdown("").unwrap();
        let got: Vec<&str> = md.lines().filter_map(|l| l.strip_prefix("### ")).collect();
        assert_eq!(got, ["H430", "H1254", "H1254A", "H1254B", "H1255", "H7225", "G26", "G3056"]);
        drop(n);
    }

    /// 되살리기: 온전한 백업의 사본만 받고, 노트 파일 자리에 놓으면 그 노트가 열린다. 망가진 파일은 열지 않는다
    #[test]
    fn restore_checks_copy() {
        let (dir, n) = temp();
        n.save("verse:43003016", "요 3:16", "백업한 노트").unwrap();
        let backup = dir.path().join("b.db");
        n.backup_to(&backup).unwrap();
        n.save("verse:43003016", "요 3:16", "나중 노트").unwrap();
        drop(n);
        let copy = dir.path().join("user.db.restore");
        std::fs::copy(&backup, &copy).unwrap();
        assert_eq!(check_user_file(&copy), Ok(1));
        replace_user_file(&dir.path().join("user.db"), &copy).unwrap();
        assert!(!copy.exists());
        let n = Notes::open(&dir.path().join("user.db")).unwrap();
        assert_eq!(n.get("verse:43003016").unwrap().unwrap().body, "백업한 노트");
        drop(n);
        // 사용자 데이터가 아닌 파일, 이 앱보다 새 형식
        let junk = dir.path().join("junk.db");
        std::fs::write(&junk, vec![7u8; 8192]).unwrap();
        assert!(check_user_file(&junk).is_err());
        assert!(Notes::open(&junk).is_err());
        let newer = dir.path().join("newer.db");
        Notes::open(&newer).unwrap().conn.execute("UPDATE meta SET v = '99' WHERE k = 'schema'", []).unwrap();
        assert!(check_user_file(&newer).unwrap_err().contains("새 형식"));
    }

    #[test]
    fn 노트_파일이_손상돼도_보관_폴더를_안다() {
        let (_dir, n) = temp();
        let user = n.path.clone();
        assert_eq!(remembered_keep_dir(&user), None);
        remember_keep_dir(&user, r"D:\자료\Scriptura").unwrap();
        drop(n);
        std::fs::write(&user, vec![7u8; 8192]).unwrap();
        assert!(Notes::open(&user).is_err());
        assert_eq!(remembered_keep_dir(&user).as_deref(), Some(r"D:\자료\Scriptura"));
        // 기본 폴더로 되돌리면 빈 글
        remember_keep_dir(&user, "").unwrap();
        assert_eq!(remembered_keep_dir(&user).as_deref(), Some(""));
    }

    /// 형식 v의 파일처럼 만든다: 그 형식에 없던 표를 지우고, 노트 하나와 (있던 형식이면) 모음 하나를 넣는다.
    /// 보관 폴더는 시험 폴더 안으로(실제 문서 폴더에 백업을 쓰지 않게)
    fn old_file(v: u32) -> (tempfile::TempDir, PathBuf) {
        let (dir, n) = temp();
        let path = n.path.clone();
        n.set_setting("keep_dir", &dir.path().join("보관").to_string_lossy()).unwrap();
        drop(n);
        let c = Connection::open(&path).unwrap();
        let drop_from = |from: u32, sql: &str| if v < from { c.execute_batch(sql).unwrap() };
        drop_from(2, "DROP TABLE note_cite;");
        drop_from(3, "DROP TABLE collection_item; DROP TABLE collection;");
        drop_from(4, "DROP TABLE reading_plan;");
        c.execute_batch(&format!(
            "UPDATE meta SET v = '{v}' WHERE k = 'schema';
             INSERT INTO note (target, label, body, anchor, created, updated) VALUES ('strong:G26', 'G26', '요 3:16 #사랑', NULL, 1, 1);"
        ))
        .unwrap();
        // 형식 2부터는 노트를 쓸 때 성구 색인도 썼다
        if v >= 2 {
            c.execute("INSERT INTO note_cite (target, from_id, to_id) VALUES ('strong:G26', 43003016, 43003016)", []).unwrap();
        }
        if v >= 3 {
            c.execute_batch(
                "INSERT INTO collection (id, title, created, updated) VALUES (1, '설교 준비', 1, 1);
                 INSERT INTO collection_item (collection, ord, data, added) VALUES (1, 0, '{}', 1);",
            )
            .unwrap();
        }
        (dir, path)
    }

    fn schema_of(c: &Connection) -> String {
        c.query_row("SELECT v FROM meta WHERE k = 'schema'", [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn 옛_형식에서_올리기() {
        for v in 1..SCHEMA {
            let (dir, path) = old_file(v);
            let n = Notes::open(&path).unwrap_or_else(|e| panic!("형식 {v}: {e}"));
            assert_eq!(schema_of(&n.conn), SCHEMA.to_string(), "형식 {v}");
            assert_eq!(n.get("strong:G26").unwrap().unwrap().body, "요 3:16 #사랑", "형식 {v}");
            assert_eq!(n.mentioning(43003016).unwrap().len(), 1, "형식 {v}");
            assert_eq!(n.keep_dir(), dir.path().join("보관"), "형식 {v}");
            let items: i64 = n.conn.query_row("SELECT count(*) FROM collection_item", [], |r| r.get(0)).unwrap();
            assert_eq!(items, i64::from(v >= 3), "형식 {v}");
            n.conn.execute("INSERT INTO reading_plan (title, books, portions, created, updated) VALUES ('t', '[]', '[]', 1, 1)", []).unwrap();
            // 올리기 전 백업: 옛 형식 그대로, 노트가 들어 있다
            let backups: Vec<_> = std::fs::read_dir(dir.path().join("보관").join("백업")).unwrap().flatten().map(|e| e.path()).collect();
            assert_eq!(backups.len(), 1, "형식 {v}");
            let name = backups[0].file_name().unwrap().to_string_lossy().to_string();
            assert!(name.starts_with(&format!("Scriptura-노트-형식{v}-올리기전-")), "{name}");
            let b = Connection::open(&backups[0]).unwrap();
            assert_eq!(schema_of(&b), v.to_string());
            assert_eq!(b.query_row("SELECT body FROM note", [], |r| r.get::<_, String>(0)).unwrap(), "요 3:16 #사랑");
            drop((n, b));
            // 다시 열면 또 올리지도, 또 백업하지도 않는다
            drop(Notes::open(&path).unwrap());
            assert_eq!(std::fs::read_dir(dir.path().join("보관").join("백업")).unwrap().count(), 1, "형식 {v}");
        }
    }

    #[test]
    fn 새_형식과_모르는_형식은_열지_않는다() {
        for bad in [(SCHEMA + 1).to_string(), "x".to_string()] {
            let (_dir, path) = old_file(SCHEMA);
            Connection::open(&path).unwrap().execute("UPDATE meta SET v = ?1 WHERE k = 'schema'", [&bad]).unwrap();
            assert!(Notes::open(&path).is_err(), "{bad}");
            let c = Connection::open(&path).unwrap();
            assert_eq!(schema_of(&c), bad);
            assert_eq!(c.query_row("SELECT count(*) FROM note", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
            drop(c);
        }
    }

    #[test]
    fn 노트_찾기는_그리스어_대소문자를_가리지_않는다() {
        let (_dir, n) = temp();
        n.save("item:yehwa/yh1", "예화", "Ἀγάπη 와 ΛΌΓΟΣ").unwrap();
        let l = |q: &str| n.list(q).unwrap().into_iter().map(|l| l.target).collect::<Vec<_>>();
        assert_eq!(l("ἀγάπη"), ["item:yehwa/yh1"]);
        assert_eq!(l("λόγος"), ["item:yehwa/yh1"]);
        assert!(l("ἀγάπης").is_empty());
        drop(n);
    }

    #[test]
    fn 시각_표기() {
        assert_eq!(stamp_of(0), "1970-01-01-0000-00");
        assert_eq!(stamp_of(1_709_164_800), "2024-02-29-0000-00");
        assert_eq!(stamp_of(1_796_342_400 + 9 * 3600 + 30 * 60 + 15), "2026-12-04-0930-15");
    }

    #[test]
    fn 쓰기_읽기_지우기() {
        let (_dir, n) = temp();
        let a = n.save("verse:43003016", "아무 이름", "하나님의 사랑").unwrap().unwrap();
        // 절 노트의 이름은 앱이 정한다
        assert_eq!(a.label, "요 3:16");
        let b = n.save("verse:43003016", "", "하나님의 사랑\n세상").unwrap().unwrap();
        assert_eq!(b.created, a.created);
        assert!(b.updated > a.updated);
        n.save("strong:G26", "G26 ἀγάπη", "아가페 연구").unwrap();
        n.save("item:dicpic/dp0002", "백향목 · 그림사전", "레바논").unwrap();
        assert_eq!(n.verses(43, 3).unwrap(), [16]);
        assert!(n.verses(43, 4).unwrap().is_empty());
        let all: Vec<String> = n.list("").unwrap().into_iter().map(|l| l.target).collect();
        assert_eq!(all, ["item:dicpic/dp0002", "strong:G26", "verse:43003016"]);
        assert_eq!(n.list("ἀγάπη").unwrap().len(), 1);
        assert_eq!(n.list("세상").unwrap()[0].preview, "하나님의 사랑 세상");
        assert!(n.save("bad", "", "x").is_err());
        assert_eq!(n.save("verse:43003016", "", "  \n ").unwrap(), None);
        assert!(n.get("verse:43003016").unwrap().is_none());
        assert!(n.verses(43, 3).unwrap().is_empty());
        let path = n.path.clone();
        drop(n);
        let n = Notes::open(&path).unwrap();
        assert_eq!(n.get("strong:G26").unwrap().unwrap().body, "아가페 연구");
        assert_eq!(n.setting("shelf").unwrap(), None);
        n.set_setting("shelf", "1").unwrap();
        n.set_setting("shelf", "2").unwrap();
        assert_eq!(n.setting("shelf").unwrap().as_deref(), Some("2"));
        drop(n);
    }
}
