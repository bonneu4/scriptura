//! 자료 모음: 연구하면서 고른 구절, 노트, 자료의 글과 인용, 내 글을 차례대로 모아 한 문서로 내보낸다.
//! 사용자 데이터 파일(노트와 같은 파일)에 둔다.
//!
//! 조각(Piece)
//!   verse  기준 절 범위와 역본들. 본문은 내보낼 때 자료 서가에서 읽는다(참조)
//!   note   연구 노트 대상. 내보낼 때 그때의 노트 글을 쓴다(참조)
//!   text   주석 문단, 책 글, 사전·문헌 항목, 또는 그 일부(quote). 담을 때의 글을 그대로 둔다(사본)
//!   memo   모음 안에서 쓰는 내 글(개요, 제목 등)
//! 같은 역본들로 바로 다음 절을 담으면 앞 구절에 잇는다(요 3:16, 3:17 → 요 3:16-17).

use crate::notes::{bad, now, Notes};
use scriptura_core::{tr, verse_count, VerseRef};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Piece {
    Verse {
        from: u32,
        to: u32,
        versions: Vec<String>,
    },
    Note {
        target: String,
    },
    Text {
        title: String,
        source: String,
        #[serde(default)]
        author: String,
        /// 마크다운(quote 이면 고른 글자 그대로)
        body: String,
        #[serde(default)]
        quote: bool,
        /// 주석 문단이 다루는 기준 절 범위
        #[serde(default, skip_serializing_if = "Option::is_none")]
        range: Option<(u32, u32)>,
    },
    Memo {
        body: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct CollectionLine {
    pub id: i64,
    pub title: String,
    pub count: usize,
    pub updated: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CItem {
    pub id: i64,
    pub piece: Piece,
}

/// 기준 장절에서 바로 다음 절(같은 책 안)
pub fn next_verse(id: u32) -> Option<u32> {
    let r = VerseRef::from_id(id)?;
    let n = verse_count(r.book, r.chapter)?;
    if r.verse < n {
        Some(VerseRef::new(r.book, r.chapter, r.verse + 1).id())
    } else {
        verse_count(r.book, r.chapter + 1).map(|_| VerseRef::new(r.book, r.chapter + 1, 1).id())
    }
}

impl Notes {
    /// 모음들(최근에 고친 것부터)
    pub fn collections(&self) -> Result<Vec<CollectionLine>, String> {
        let mut st = self
            .conn
            .prepare_cached(
                "SELECT c.id, c.title, c.updated, (SELECT count(*) FROM collection_item i WHERE i.collection = c.id)
                 FROM collection c ORDER BY c.updated DESC, c.id DESC",
            )
            .map_err(bad)?;
        let rows = st
            .query_map([], |r| Ok(CollectionLine { id: r.get(0)?, title: r.get(1)?, updated: r.get(2)?, count: r.get::<_, i64>(3)? as usize }))
            .map_err(bad)?;
        rows.collect::<Result<_, _>>().map_err(bad)
    }

    pub fn collection_new(&self, title: &str) -> Result<i64, String> {
        let fallback = tr!(ko: "새 모음", en: "New collection");
        let title = if title.trim().is_empty() { fallback.as_str() } else { title.trim() };
        let t = now();
        self.conn.execute("INSERT INTO collection (title, created, updated) VALUES (?1, ?2, ?2)", params![title, t]).map_err(bad)?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn collection_rename(&self, id: i64, title: &str) -> Result<(), String> {
        if title.trim().is_empty() {
            return Err(tr!(ko: "모음 이름이 비어 있어요.", en: "The collection name is empty."));
        }
        self.in_tx(|| {
            self.touch(id)?;
            self.conn.execute("UPDATE collection SET title = ?2 WHERE id = ?1", params![id, title.trim()]).map_err(bad)?;
            Ok(())
        })
    }

    /// 여러 문장을 한 번에 쓴다: 중간에 실패하면 모두 되돌린다(f 안에서 다시 in_tx 를 부르지 않는다)
    fn in_tx<T>(&self, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        let tx = self.conn.unchecked_transaction().map_err(bad)?;
        let out = f()?;
        tx.commit().map_err(bad)?;
        Ok(out)
    }

    pub fn collection_delete(&self, id: i64) -> Result<(), String> {
        let tx = self.conn.unchecked_transaction().map_err(bad)?;
        tx.execute("DELETE FROM collection_item WHERE collection = ?1", [id]).map_err(bad)?;
        tx.execute("DELETE FROM collection WHERE id = ?1", [id]).map_err(bad)?;
        tx.commit().map_err(bad)
    }

    pub fn collection_title(&self, id: i64) -> Result<String, String> {
        self.conn
            .query_row("SELECT title FROM collection WHERE id = ?1", [id], |r| r.get(0))
            .optional()
            .map_err(bad)?
            .ok_or_else(|| tr!(ko: "모음을 찾지 못했어요.", en: "Couldn't find the collection."))
    }

    fn touch(&self, id: i64) -> Result<(), String> {
        let n = self.conn.execute("UPDATE collection SET updated = max(?2, updated + 1) WHERE id = ?1", params![id, now()]).map_err(bad)?;
        if n == 0 {
            return Err(tr!(ko: "모음을 찾지 못했어요.", en: "Couldn't find the collection."));
        }
        Ok(())
    }

    pub fn collection_items(&self, id: i64) -> Result<Vec<CItem>, String> {
        let mut st = self.conn.prepare_cached("SELECT id, data FROM collection_item WHERE collection = ?1 ORDER BY ord, id").map_err(bad)?;
        let rows = st.query_map([id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).map_err(bad)?;
        let mut out = Vec::new();
        for row in rows {
            let (id, data) = row.map_err(bad)?;
            // 읽지 못하는 조각(앞으로 생길 종류)은 건너뛴다
            if let Ok(piece) = serde_json::from_str(&data) {
                out.push(CItem { id, piece });
            }
        }
        Ok(out)
    }

    fn last_item(&self, collection: i64) -> Result<Option<CItem>, String> {
        let mut st = self.conn.prepare_cached("SELECT id, data FROM collection_item WHERE collection = ?1 ORDER BY ord DESC, id DESC").map_err(bad)?;
        let rows = st.query_map([collection], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).map_err(bad)?;
        for row in rows {
            let (id, data) = row.map_err(bad)?;
            if let Ok(piece) = serde_json::from_str(&data) {
                return Ok(Some(CItem { id, piece }));
            }
        }
        Ok(None)
    }

    /// 모음 끝에 담는다(구절은 앞 조각에 이을 수 있다). 돌려주는 값 = 조각 id
    pub fn collect_add(&self, collection: i64, piece: Piece) -> Result<i64, String> {
        if let Piece::Verse { from, to, versions } = &piece {
            if from > to || VerseRef::from_id(*from).is_none() || VerseRef::from_id(*to).is_none() || from / 1_000_000 != to / 1_000_000 {
                return Err(tr!(ko: "잘못된 구절 범위예요.", en: "That verse range isn't valid."));
            }
            if versions.is_empty() {
                return Err(tr!(ko: "담을 역본이 없어요.", en: "There's no Bible version to add from."));
            }
            if let Some(last) = self.last_item(collection)? {
                if let Piece::Verse { from: lf, to: lt, versions: lv } = &last.piece {
                    if lv == versions && next_verse(*lt) == Some(*from) {
                        let joined = Piece::Verse { from: *lf, to: *to, versions: lv.clone() };
                        self.collect_update(last.id, &joined)?;
                        return Ok(last.id);
                    }
                }
            }
        }
        let data = serde_json::to_string(&piece).map_err(|e| e.to_string())?;
        self.in_tx(|| {
            self.touch(collection)?;
            self.conn
                .execute(
                    "INSERT INTO collection_item (collection, ord, data, added)
                     VALUES (?1, (SELECT coalesce(max(ord), 0) + 1 FROM collection_item WHERE collection = ?1), ?2, ?3)",
                    params![collection, data, now()],
                )
                .map_err(bad)?;
            Ok(self.conn.last_insert_rowid())
        })
    }

    fn item_collection(&self, item: i64) -> Result<i64, String> {
        self.conn
            .query_row("SELECT collection FROM collection_item WHERE id = ?1", [item], |r| r.get(0))
            .optional()
            .map_err(bad)?
            .ok_or_else(|| tr!(ko: "모음 조각을 찾지 못했어요.", en: "Couldn't find that collection item."))
    }

    pub fn collect_update(&self, item: i64, piece: &Piece) -> Result<(), String> {
        let c = self.item_collection(item)?;
        let data = serde_json::to_string(piece).map_err(|e| e.to_string())?;
        self.in_tx(|| {
            self.conn.execute("UPDATE collection_item SET data = ?2 WHERE id = ?1", params![item, data]).map_err(bad)?;
            self.touch(c)
        })
    }

    pub fn collect_remove(&self, item: i64) -> Result<(), String> {
        let c = self.item_collection(item)?;
        self.in_tx(|| {
            self.conn.execute("DELETE FROM collection_item WHERE id = ?1", [item]).map_err(bad)?;
            self.touch(c)
        })
    }

    /// 보이는 차례의 to 번째(0부터, 넘으면 맨 끝)로 옮긴다. 읽지 못하는 조각도 함께 차례를 다시 매긴다(번호가 겹치지 않게)
    pub fn collect_place(&self, item: i64, to: usize) -> Result<(), String> {
        let c = self.item_collection(item)?;
        let shown: Vec<i64> = self.collection_items(c)?.into_iter().map(|i| i.id).filter(|&i| i != item).collect();
        let mut all: Vec<i64> = self
            .conn
            .prepare_cached("SELECT id FROM collection_item WHERE collection = ?1 ORDER BY ord, id")
            .and_then(|mut st| st.query_map([c], |r| r.get(0))?.collect())
            .map_err(bad)?;
        all.retain(|&i| i != item);
        let at_id = |id: &i64| all.iter().position(|i| i == id);
        let at = match (shown.get(to), shown.last()) {
            (Some(before), _) => at_id(before).unwrap_or(all.len()),
            (None, Some(last)) => at_id(last).map_or(all.len(), |p| p + 1),
            (None, None) => all.len(),
        };
        all.insert(at, item);
        self.in_tx(|| {
            for (n, id) in all.iter().enumerate() {
                self.conn.execute("UPDATE collection_item SET ord = ?2 WHERE id = ?1", params![id, n as i64 + 1]).map_err(bad)?;
            }
            self.touch(c)
        })
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> (tempfile::TempDir, Notes) {
        let dir = tempfile::tempdir().unwrap();
        let n = Notes::open(&dir.path().join("user.db")).unwrap();
        (dir, n)
    }

    fn v(from: u32, to: u32) -> Piece {
        Piece::Verse { from, to, versions: vec!["krv".into()] }
    }

    #[test]
    fn 모음() {
        let (_dir, n) = temp();
        assert_eq!(next_verse(43003036), Some(43004001));
        assert_eq!(next_verse(43021025), None);
        let c = n.collection_new(" ").unwrap();
        assert_eq!(n.collection_title(c).unwrap(), "새 모음");
        // 바로 다음 절은 잇는다(장을 넘어도), 떨어진 절이나 다른 역본은 따로
        n.collect_add(c, v(43003016, 43003016)).unwrap();
        n.collect_add(c, v(43003017, 43003017)).unwrap();
        n.collect_add(c, v(43003018, 43003036)).unwrap();
        n.collect_add(c, v(43004001, 43004001)).unwrap();
        n.collect_add(c, v(43004003, 43004003)).unwrap();
        n.collect_add(c, Piece::Verse { from: 43004004, to: 43004004, versions: vec!["kjv".into()] }).unwrap();
        let memo = n.collect_add(c, Piece::Memo { body: "## 서론".into() }).unwrap();
        n.collect_add(c, Piece::Note { target: "verse:43003016".into() }).unwrap();
        let items = n.collection_items(c).unwrap();
        assert_eq!(items[0].piece, v(43003016, 43004001));
        assert_eq!(items[1].piece, v(43004003, 43004003));
        assert_eq!(items.len(), 5);
        assert!(n.collect_add(c, v(43003017, 43003016)).is_err());
        assert!(n.collect_add(c, v(43003016, 44001001)).is_err());
        n.collect_place(memo, 1).unwrap();
        let kinds = |n: &Notes| n.collection_items(c).unwrap().into_iter().map(|i| serde_json::to_value(&i.piece).unwrap()["kind"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(kinds(&n), ["verse", "memo", "verse", "verse", "note"]);
        n.collect_place(memo, 0).unwrap();
        assert_eq!(kinds(&n)[0], "memo");
        n.collect_update(memo, &Piece::Memo { body: "## 본론".into() }).unwrap();
        assert_eq!(n.collection_items(c).unwrap()[0].piece, Piece::Memo { body: "## 본론".into() });
        n.collect_remove(memo).unwrap();
        assert_eq!(kinds(&n), ["verse", "verse", "verse", "note"]);
        // 정한 자리로 옮기기
        let note = n.collection_items(c).unwrap()[3].id;
        n.collect_place(note, 0).unwrap();
        assert_eq!(kinds(&n), ["note", "verse", "verse", "verse"]);
        n.collect_place(note, 2).unwrap();
        assert_eq!(kinds(&n), ["verse", "verse", "note", "verse"]);
        n.collect_place(note, 99).unwrap();
        assert_eq!(kinds(&n), ["verse", "verse", "verse", "note"]);
        let c2 = n.collection_new("부활절").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        n.collection_rename(c, "요한복음 3장").unwrap();
        let list = n.collections().unwrap();
        assert_eq!((list[0].id, list[0].title.as_str(), list[0].count), (c, "요한복음 3장", 4));
        assert_eq!(list[1].id, c2);
        n.collection_delete(c).unwrap();
        assert!(n.collection_title(c).is_err());
        assert!(n.collection_items(c).unwrap().is_empty());
        drop(n);
    }

    #[test]
    fn 읽지_못하는_조각이_있을_때_옮기기() {
        let (_dir, n) = temp();
        let c = n.collection_new("t").unwrap();
        let a = n.collect_add(c, Piece::Memo { body: "a".into() }).unwrap();
        let b = n.collect_add(c, Piece::Memo { body: "b".into() }).unwrap();
        // 앞으로 생길 종류처럼 읽지 못하는 조각(보이지 않는다)
        n.conn.execute("INSERT INTO collection_item (collection, ord, data, added) VALUES (?1, 3, ?2, 1)", params![c, r#"{"kind":"future"}"#]).unwrap();
        let x: i64 = n.conn.last_insert_rowid();
        let d = n.collect_add(c, Piece::Memo { body: "d".into() }).unwrap();
        assert_eq!(n.collection_items(c).unwrap().iter().map(|i| i.id).collect::<Vec<_>>(), [a, b, d]);
        // d 를 맨 앞으로: 차례 번호가 겹치지 않고, 숨은 조각은 b 뒤에 남는다
        n.collect_place(d, 0).unwrap();
        let ords: Vec<(i64, i64)> = n
            .conn
            .prepare("SELECT id, ord FROM collection_item WHERE collection = ?1 ORDER BY ord")
            .unwrap()
            .query_map([c], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(ords, [(d, 1), (a, 2), (b, 3), (x, 4)]);
        // 맨 끝으로: 마지막으로 보이는 조각 바로 뒤
        n.collect_place(d, 99).unwrap();
        assert_eq!(n.collection_items(c).unwrap().iter().map(|i| i.id).collect::<Vec<_>>(), [a, b, d]);
        drop(n);
    }
}
