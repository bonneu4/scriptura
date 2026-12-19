//! 시험에서 함께 쓰는 것. 시험 폴더 안의 shelf 가 서가다.

use crate::State;
use scriptura_library::import::{check, write};
use scriptura_library::notes::Notes;
use scriptura_library::Library;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

fn version(id: &str) -> String {
    format!(
        r#"{{"format":"scriptura/1","id":"{id}","kind":"역본","title":"{id} 제목","language":"ko","versification":"기준","source":"시험","license":"시험","made":"2026-12-01"}}"#
    )
}

/// ID 가 id 인 작은 역본을 `file` 이름으로 만든다
pub(crate) fn make(dir: &Path, id: &str, file: &str) {
    add(dir, file, &version(id), &[r#"{"ref":"JHN 1:1","text":"태초에 말씀이 계시니라"}"#]);
}

/// 중간 형식(manifest, 줄들)으로 서가에 자료 파일 하나를 만든다
pub(crate) fn add(dir: &Path, file: &str, manifest: &str, lines: &[&str]) {
    let (rep, prep) = check(&folder(dir, file, manifest, lines));
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    write(&prep.unwrap(), &dir.join("shelf").join(file), false).unwrap();
}

/// 장절이 기준과 다른 역본. verses = (절, 글), map = (절, 기준 범위, 종류)
pub(crate) fn mapped(dir: &Path, id: &str, verses: &[(&str, &str)], map: &[(&str, &str, &str)]) {
    let lines: Vec<String> = verses.iter().map(|(r, t)| serde_json::json!({ "ref": r, "text": t }).to_string()).collect();
    let src = source(dir, id, &lines.iter().map(String::as_str).collect::<Vec<_>>());
    let map: Vec<String> = map.iter().map(|(r, to, kind)| serde_json::json!({ "ref": r, "to": to, "kind": kind }).to_string()).collect();
    std::fs::write(src.join("versification.jsonl"), map.join("\n")).unwrap();
    let (rep, prep) = check(&src);
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    write(&prep.unwrap(), &dir.join("shelf").join(format!("{id}.scriptura")), false).unwrap();
}

/// 역본의 중간 형식 폴더
pub(crate) fn source(dir: &Path, id: &str, lines: &[&str]) -> PathBuf {
    folder(dir, &format!("new-{id}"), &version(id), lines)
}

fn folder(dir: &Path, name: &str, manifest: &str, lines: &[&str]) -> PathBuf {
    let src = dir.join(format!("src-{name}"));
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(src.join("manifest.json"), manifest).unwrap();
    std::fs::write(src.join("data.jsonl"), lines.join("\n")).unwrap();
    src
}

/// 시험 서가를 연 앱 상태. 노트 파일은 열지 않았다
pub(crate) fn state(dir: &Path) -> State {
    State {
        lib: Mutex::new(Library::load(&dir.join("shelf"))),
        notes: Mutex::new(Err("시험".into())),
        shelf: Mutex::default(),
        importing: false.into(),
    }
}

/// 시험 서가와 새 노트 파일을 연 앱 상태
pub(crate) fn state_with_notes(dir: &Path) -> State {
    State { notes: Mutex::new(Notes::open(&dir.join("user.db"))), ..state(dir) }
}
