//! 시험에서 함께 쓰는 것.

use crate::import::{check, write};
use crate::Store;
use scriptura_core::{parse_query, VerseRef};
use tempfile::TempDir;

/// 짧은 역본 하나(요한복음 세 절과 아가 한 절)
pub(crate) fn sample() -> (TempDir, Store) {
    let d = tempfile::tempdir().unwrap();
    let src = d.path().join("src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(
        src.join("manifest.json"),
        r#"{"format":"scriptura/1","id":"t","kind":"역본","title":"시험","language":"ko","versification":"기준","source":"시험","license":"시험","made":"2026-11-29"}"#,
    )
    .unwrap();
    std::fs::write(
        src.join("data.jsonl"),
        [
            r#"{"ref":"JHN 6:9","text":"여기 한 아이가 있어 보리떡 다섯 개와 물고기 두 마리를 가졌나이다"}"#,
            r#"{"ref":"JHN 6:35","text":"예수께서 가라사대 나는 생명의 떡이니"}"#,
            r#"{"ref":"JHN 6:48","text":"내가 곧 생명의 떡이로라"}"#,
            r#"{"ref":"SNG 6:13","text":"Return, return, <i>O</i> Shulamite"}"#,
        ]
        .join("\n"),
    )
    .unwrap();
    std::fs::write(src.join("versification.jsonl"), r#"{"ref":"SNG 6:13","to":"SNG 6:13-14","kind":"걸침"}"#).unwrap();
    let (rep, prep) = check(&src);
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    let file = d.path().join("t.scriptura");
    write(&prep.unwrap(), &file, false).unwrap();
    let s = Store::open(&file).unwrap();
    (d, s)
}

/// 검색한 절들의 장절
pub(crate) fn find(s: &Store, q: &str) -> Vec<String> {
    s.search(&parse_query(q), (1, 66))
        .unwrap()
        .into_iter()
        .map(|seq| {
            let r = VerseRef::from_id(seq).unwrap();
            format!("{}:{}", r.chapter, r.verse)
        })
        .collect()
}

/// 시편 119편의 절들이 texts 인 역본(1절부터 차례대로)
pub(crate) fn psalm_119(texts: &[String]) -> (TempDir, Store) {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(
        d.path().join("manifest.json"),
        r#"{"format":"scriptura/1","id":"t","kind":"역본","title":"시험","language":"ko","versification":"기준","source":"시험","license":"시험","made":"2026-12-19"}"#,
    )
    .unwrap();
    let lines: Vec<String> =
        texts.iter().zip(1..).map(|(t, v)| serde_json::json!({ "ref": format!("PSA 119:{v}"), "text": t }).to_string()).collect();
    std::fs::write(d.path().join("data.jsonl"), lines.join("\n")).unwrap();
    let file = d.path().join("t.scriptura");
    write(&check(d.path()).1.unwrap(), &file, false).unwrap();
    let s = Store::open(&file).unwrap();
    (d, s)
}
