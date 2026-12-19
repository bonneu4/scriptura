//! 자료 서가: 폴더 안의 자료 파일들.

use super::{Store, EXT};
use scriptura_core::tr;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// 자료 서가: 폴더 안의 *.scriptura 를 모두 연다.
pub struct Library {
    pub dir: PathBuf,
    /// 사용자가 정한 순서(arrange). 정하지 않은 자료는 뒤에 기본 순서로
    pub stores: Vec<Store>,
    /// 끈 자료의 ID. 꺼진 자료는 본문·절 패널·단어 탭에 나오지 않는다(링크로 직접 열 수는 있다)
    pub off: HashSet<String>,
    /// 열지 못한 파일들
    pub problems: Vec<String>,
}

impl Library {
    pub fn load(dir: &Path) -> Library {
        let mut stores = Vec::new();
        let mut problems = Vec::new();
        if let Ok(entries) = std::fs::read_dir(dir) {
            for e in entries.flatten() {
                let path = e.path();
                if path.extension().and_then(|x| x.to_str()) != Some(EXT) {
                    continue;
                }
                match Store::open(&path) {
                    Ok(s) => stores.push(s),
                    Err(err) => problems.push(err),
                }
            }
        }
        // 한국어 자료를 먼저, 그다음 제목 순
        stores.sort_by(|a, b| {
            (a.info.language != "ko", &a.info.title).cmp(&(b.info.language != "ko", &b.info.title))
        });
        Library { dir: dir.to_path_buf(), stores, off: HashSet::new(), problems }
    }

    /// 사용자가 정한 순서와 끈 자료를 적용한다. order 에 없는 자료는 뒤에 기본 순서 그대로 둔다
    pub fn arrange(&mut self, order: &[String], off: &[String]) {
        let rank = |id: &str| order.iter().position(|o| o == id).unwrap_or(order.len());
        // 안정 정렬이라 order 에 없는 자료끼리는 기본 순서가 남는다
        self.stores.sort_by_key(|s| rank(&s.info.id));
        self.off = off.iter().filter(|id| self.get(id).is_some()).cloned().collect();
    }

    pub fn get(&self, id: &str) -> Option<&Store> {
        self.stores.iter().find(|s| s.info.id == id)
    }

    /// 자료 하나. 없으면 화면에 보일 글
    pub fn need(&self, id: &str) -> Result<&Store, String> {
        self.get(id).ok_or_else(|| tr!(ko: "'{id}' 자료가 없어요.", en: "There's no data named '{id}'."))
    }

    pub fn active(&self) -> impl Iterator<Item = &Store> {
        self.stores.iter().filter(|s| !self.off.contains(&s.info.id))
    }
}

/// 자료 서가 폴더. SCRIPTURA_LIBRARY 가 있으면 그것, 없으면 사용자 데이터 폴더/app.scriptura.desktop/library
pub fn library_dir() -> PathBuf {
    if let Ok(p) = std::env::var("SCRIPTURA_LIBRARY") {
        return PathBuf::from(p);
    }
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("app.scriptura.desktop").join("library")
}

/// 설치 파일에 든 자료(from)로 빈 서가(to)를 채운다. 돌려주는 값 = 넣은 자료 수.
/// 서가 폴더에 무엇이든 있으면 손대지 않는다(사용자의 자료를 덮어쓰지 않는다).
/// 옆 폴더에 모두 복사한 뒤 이름을 바꾼다: 도중에 멈춰도 덜 찬 서가가 생기지 않고, 다음에 열 때 처음부터 다시 한다
pub fn fill_empty_library(from: &Path, to: &Path) -> std::io::Result<usize> {
    let files: Vec<PathBuf> = match std::fs::read_dir(from) {
        Ok(d) => d.flatten().map(|e| e.path()).filter(|p| p.extension().and_then(|x| x.to_str()) == Some(EXT)).collect(),
        Err(_) => return Ok(0),
    };
    let there = to.exists();
    if files.is_empty() || (there && std::fs::read_dir(to)?.next().is_some()) {
        return Ok(0);
    }
    let part = to.with_extension("new");
    if part.exists() {
        std::fs::remove_dir_all(&part)?;
    }
    std::fs::create_dir_all(&part)?;
    for f in &files {
        std::fs::copy(f, part.join(f.file_name().unwrap_or_default()))?;
    }
    if there {
        std::fs::remove_dir(to)?;
    }
    std::fs::rename(&part, to)?;
    Ok(files.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::{check, write};

    #[test]
    fn 서가_순서와_끈_자료() {
        let d = tempfile::tempdir().unwrap();
        for (id, title, lang) in [("a", "가", "ko"), ("b", "나", "ko"), ("c", "Alpha", "en")] {
            let src = d.path().join(format!("src-{id}"));
            std::fs::create_dir_all(&src).unwrap();
            std::fs::write(
                src.join("manifest.json"),
                format!(r#"{{"format":"scriptura/1","id":"{id}","kind":"역본","title":"{title}","language":"{lang}","versification":"기준","source":"시험","license":"시험","made":"2026-11-30"}}"#),
            )
            .unwrap();
            std::fs::write(src.join("data.jsonl"), r#"{"ref":"JHN 3:16","text":"본문"}"#).unwrap();
            let (_, prep) = check(&src);
            write(&prep.unwrap(), &d.path().join("lib").join(format!("{id}.scriptura")), false).unwrap();
        }
        let mut lib = Library::load(&d.path().join("lib"));
        let ids = |l: &Library| l.stores.iter().map(|s| s.info.id.clone()).collect::<Vec<_>>();
        // 기본: 한국어 먼저, 제목 순
        assert_eq!(ids(&lib), ["a", "b", "c"]);
        // 정한 순서, 없는 ID 는 무시, 정하지 않은 자료는 뒤에
        lib.arrange(&["c".into(), "zz".into(), "b".into()], &["b".into(), "zz".into()]);
        assert_eq!(ids(&lib), ["c", "b", "a"]);
        assert_eq!(lib.off.iter().collect::<Vec<_>>(), ["b"]);
        assert_eq!(lib.active().map(|s| s.info.id.as_str()).collect::<Vec<_>>(), ["c", "a"]);
    }

    #[test]
    fn 빈_서가만_설치_파일의_자료로_채운다() {
        let d = tempfile::tempdir().unwrap();
        let (from, to) = (d.path().join("data"), d.path().join("app").join("library"));
        // 자료 없이 만든 설치 파일: 아무것도 하지 않고 서가 폴더도 만들지 않는다
        assert_eq!(fill_empty_library(&from, &to).unwrap(), 0);
        assert!(!to.exists());
        std::fs::create_dir_all(&from).unwrap();
        for (n, t) in [("krv.scriptura", "새 개역"), ("kjv.scriptura", "새 KJV"), ("읽어보기.txt", "")] {
            std::fs::write(from.join(n), t).unwrap();
        }
        // 지난번에 복사하다 만 폴더가 있어도 처음부터 다시
        std::fs::create_dir_all(to.with_extension("new")).unwrap();
        std::fs::write(to.with_extension("new").join("krv.scriptura"), "잘린").unwrap();
        assert_eq!(fill_empty_library(&from, &to).unwrap(), 2);
        assert_eq!(std::fs::read_to_string(to.join("krv.scriptura")).unwrap(), "새 개역");
        assert!(!to.join("읽어보기.txt").exists() && !to.with_extension("new").exists());
        // 사용자의 자료가 있으면 덮어쓰지도 더하지도 않는다
        std::fs::remove_file(to.join("kjv.scriptura")).unwrap();
        std::fs::write(to.join("krv.scriptura"), "내 것").unwrap();
        assert_eq!(fill_empty_library(&from, &to).unwrap(), 0);
        assert_eq!(std::fs::read_to_string(to.join("krv.scriptura")).unwrap(), "내 것");
        assert!(!to.join("kjv.scriptura").exists());
        std::fs::remove_file(to.join("krv.scriptura")).unwrap();
        assert_eq!(fill_empty_library(&from, &to).unwrap(), 2);
    }
}
