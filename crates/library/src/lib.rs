//! Scriptura 자료: 자료 파일, 자료 서가, 자료 받기 목록, 연구 노트, 자료 모음.

pub mod catalog;
pub mod collect;
pub mod files;
pub mod import;
pub mod kind;
pub mod markdown;
pub mod notes;
pub mod reader;
pub mod store;
#[cfg(test)]
mod testing;
pub mod text;

pub use import::Token;
pub use kind::Kind;
pub use store::{fill_empty_library, library_dir, DocRef, EntryLine, Info, Library, Mention, Row, Store, StrongUse, EXT};
/// 앱 틀이 SQLite 오류의 종류를 보려고(db_message)
pub use rusqlite;

use scriptura_core::tr;
use std::sync::OnceLock;

static ERROR_LOG: OnceLock<fn(&str)> = OnceLock::new();

/// 앱 틀이 기록 함수를 준다. 자료 쪽에서 우리말로 바꾼 오류의 원래 글을 기록에 남긴다
pub fn set_error_log(f: fn(&str)) {
    let _ = ERROR_LOG.set(f);
}

pub(crate) fn log_error(raw: &str) {
    if let Some(f) = ERROR_LOG.get() {
        f(raw);
    }
}

/// SQLite 오류 → 화면에 보일 글(화면 언어). 원래 글은 기록에만 남긴다(부르는 쪽이)
pub fn db_message(e: &rusqlite::Error) -> String {
    use rusqlite::ErrorCode::*;
    let other = || tr!(ko: "자료를 처리하지 못했어요. 자세한 내용은 기록(logs)에 남겼어요.", en: "Something went wrong with the data. Details are in the log (logs).");
    match e {
        rusqlite::Error::SqliteFailure(f, _) => match f.code {
            DatabaseBusy | DatabaseLocked => tr!(ko: "파일을 다른 작업이 쓰고 있어요. 잠시 뒤 다시 해 주세요.", en: "The file is busy with another task. Try again in a moment."),
            ReadOnly => tr!(ko: "파일에 쓸 수 없어요(읽기 전용이에요).", en: "Can't write to the file (it's read-only)."),
            DiskFull => tr!(ko: "디스크가 가득 차서 쓰지 못했어요.", en: "The disk is full, so nothing was written."),
            DatabaseCorrupt | NotADatabase => tr!(
                ko: "파일이 손상됐어요. 노트 파일이면 설정 → 보관과 백업에서 백업을 되살려 주세요.",
                en: "The file is damaged. If it's your notes file, restore a backup in Settings → Keep and back up."
            ),
            CannotOpen => tr!(ko: "파일을 열지 못했어요.", en: "Couldn't open the file."),
            SystemIoFailure => tr!(ko: "파일을 읽거나 쓰지 못했어요. 디스크를 확인해 주세요.", en: "Couldn't read or write the file. Check the disk."),
            PermissionDenied => tr!(ko: "파일에 접근할 권한이 없어요.", en: "No permission to use the file."),
            _ => other(),
        },
        rusqlite::Error::QueryReturnedNoRows => tr!(ko: "찾는 항목이 없어요.", en: "Couldn't find that item."),
        _ => other(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn db_errors_in_korean() {
        let busy = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY), None);
        assert!(db_message(&busy).contains("다른 작업"));
        let full = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL), Some("database or disk is full".into()));
        assert!(db_message(&full).contains("디스크가 가득"));
        assert_eq!(db_message(&rusqlite::Error::QueryReturnedNoRows), "찾는 항목이 없어요.");
    }
}
