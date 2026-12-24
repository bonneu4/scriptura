//! 파일 쓰기: 쓰다 멈춰도 있던 파일이 잘리지 않게 한다.

use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// 파일 하나를 통째로 바꾼다. 옆의 임시 파일에 다 쓴 뒤 이름을 바꾸므로, 실패하면 있던 파일이 그대로 남는다
pub fn write_atomic(path: &Path, text: &[u8]) -> io::Result<()> {
    let tmp = beside(path, ".tmp");
    let done = File::create(&tmp)
        .and_then(|mut f| {
            f.write_all(text)?;
            f.sync_all()
        })
        .and_then(|()| std::fs::rename(&tmp, path));
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}

/// 다 만든 파일을 제자리에 놓는다. 디스크에 다 쓰인 뒤에 이름을 바꾼다: 바꾼 직후 전원이 나가도 덜 쓰인 파일이 제 이름을 갖지 않게
pub fn put_in_place(made: &Path, path: &Path) -> io::Result<()> {
    sync(made)?;
    std::fs::rename(made, path)
}

/// 닫은 파일이 디스크에 다 쓰일 때까지 기다린다
pub fn sync(path: &Path) -> io::Result<()> {
    File::options().write(true).open(path)?.sync_all()
}

/// 같은 폴더의 곁 파일: 이름 뒤에 글을 붙인다(user.db → user.db-wal)
pub fn beside(path: &Path, tail: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(tail);
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewriting_leaves_only_the_new_text() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("복구.md");
        write_atomic(&file, "먼저 남긴 글".as_bytes()).unwrap();
        write_atomic(&file, "새 글".as_bytes()).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "새 글");
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1);
    }
}
