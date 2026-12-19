//! 보관 폴더: 노트 내보내기, 백업(자동·손으로), 폴더 열기

use crate::shelf::{apply, shelf_prefs};
use crate::views::{err, no_folder, no_write};
use crate::{lock, log, with_notes, State};
use scriptura_core::tr;
use scriptura_library::files::{beside, write_atomic};
use scriptura_library::notes::{check_user_file, keep_dir_from, remember_keep_dir, remembered_keep_dir, replace_user_file, user_file, Notes};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct KeepInfo {
    /// 보관 폴더(내보내기). 백업 파일은 그 안의 백업 폴더에 둔다
    pub(crate) dir: String,
    /// 백업 파일 수와 가장 최근 백업 파일 이름
    pub(crate) backups: usize,
    pub(crate) last: Option<String>,
}

pub(crate) const AUTO_PREFIX: &str = "Scriptura-노트-자동-";
pub(crate) const HAND_PREFIX: &str = "Scriptura-노트-백업-";
/// 자동 백업: 이만큼 지났을 때 새로 하고, 이만큼만 남긴다
pub(crate) const AUTO_EVERY: Duration = Duration::from_secs(20 * 3600);
pub(crate) const AUTO_KEEP: usize = 20;

/// 백업 파일들(최근 것부터). auto = 자동 백업만
pub(crate) fn backups(dir: &Path, auto_only: bool) -> Vec<(PathBuf, SystemTime)> {
    let mut out: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let ours = name.ends_with(".db") && (name.starts_with(AUTO_PREFIX) || (!auto_only && name.starts_with(HAND_PREFIX)));
            let time = e.metadata().and_then(|m| m.modified()).ok()?;
            ours.then(|| (e.path(), time))
        })
        .collect();
    out.sort_by_key(|a| std::cmp::Reverse(a.1));
    out
}

pub(crate) fn keep_info(n: &Notes) -> KeepInfo {
    let bdir = n.backup_dir();
    let list = backups(&bdir, false);
    KeepInfo {
        dir: n.keep_dir().display().to_string(),
        backups: list.len(),
        last: list.first().and_then(|(p, _)| p.file_name()).map(|f| f.to_string_lossy().to_string()),
    }
}

/// 화면이 보낸 시각 표기(파일 이름에 쓴다): 숫자와 - 만
pub(crate) fn check_stamp(stamp: &str) -> Result<(), String> {
    let ok = !stamp.is_empty() && stamp.len() <= 20 && stamp.chars().all(|c| c.is_ascii_digit() || c == '-');
    ok.then_some(()).ok_or_else(|| tr!(ko: "잘못된 시각 표기: {stamp}", en: "Invalid time stamp: {stamp}"))
}

#[tauri::command]
pub(crate) fn keep_get(state: tauri::State<State>) -> Result<KeepInfo, String> {
    with_notes(&state, |n| Ok(keep_info(n)))
}

/// 보관 폴더를 바꾼다(빈 글이면 기본 폴더로). 절대 경로여야 하고, 없으면 만든다
#[tauri::command]
pub(crate) fn keep_set(state: tauri::State<State>, dir: String) -> Result<KeepInfo, String> {
    let dir = dir.trim().trim_matches('"').to_string();
    with_notes(&state, |n| {
        if !dir.is_empty() {
            let p = Path::new(&dir);
            if !p.is_absolute() {
                return Err(tr!(ko: "전체 경로를 넣어 주세요(예: D:\\자료\\Scriptura): {dir}", en: "Enter a full path (for example D:\\Data\\Scriptura): {dir}"));
            }
            std::fs::create_dir_all(p).map_err(|e| no_folder(p, e))?;
        }
        n.set_setting("keep_dir", &dir).map_err(err)?;
        note_keep_dir(n);
        Ok(keep_info(n))
    })
}

/// 모든 노트를 보관 폴더에 마크다운 파일 하나로. stamp = 파일 이름의 시각, when = 글머리에 적을 시각
#[tauri::command(async)]
pub(crate) fn note_export(state: tauri::State<State>, stamp: String, when: String) -> Result<String, String> {
    check_stamp(&stamp)?;
    with_notes(&state, |n| {
        let (md, count) = n.export_markdown(&tr!(ko: "내보낸 때: {when}", en: "Exported: {when}")).map_err(err)?;
        if count == 0 {
            return Err(tr!(ko: "내보낼 노트가 없어요.", en: "There are no notes to export."));
        }
        let dir = n.keep_dir();
        std::fs::create_dir_all(&dir).map_err(|e| no_folder(&dir, e))?;
        let file = dir.join(format!("Scriptura-노트-{stamp}.md"));
        write_atomic(&file, md.as_bytes()).map_err(|e| no_write(&file, e))?;
        Ok(file.display().to_string())
    })
}

/// 사용자 데이터 백업. auto 이면 마지막 자동 백업에서 20시간이 지났을 때만 하고, 오래된 자동 백업은 20개만 남긴다.
/// 돌려주는 값 = 만든 파일(하지 않았으면 None)
#[tauri::command(async)]
pub(crate) fn user_backup(state: tauri::State<State>, stamp: String, auto: bool) -> Result<Option<String>, String> {
    check_stamp(&stamp)?;
    with_notes(&state, |n| Ok(backup(n, &stamp, auto)?.map(|f| f.display().to_string())))
}

fn backup(n: &Notes, stamp: &str, auto: bool) -> Result<Option<PathBuf>, String> {
    let dir = n.backup_dir();
    if auto && backups(&dir, true).first().is_some_and(|(_, t)| t.elapsed().is_ok_and(|e| e < AUTO_EVERY)) {
        return Ok(None);
    }
    let file = dir.join(format!("{}{stamp}.db", if auto { AUTO_PREFIX } else { HAND_PREFIX }));
    n.backup_to(&file)?;
    if auto {
        for (old, _) in backups(&dir, true).into_iter().skip(AUTO_KEEP) {
            let _ = std::fs::remove_file(old);
        }
    }
    Ok(Some(file))
}

/// 보관 폴더(backup 이면 그 안의 백업 폴더)를 파일 탐색기로 연다
#[tauri::command]
pub(crate) fn keep_open(state: tauri::State<State>, backup: bool) -> Result<(), String> {
    let keep = keep_dir_of(&lock(&state.notes));
    let dir = if backup { keep.join("백업") } else { keep };
    std::fs::create_dir_all(&dir).map_err(|e| no_folder(&dir, e))?;
    #[cfg(windows)]
    let opener = "explorer";
    #[cfg(target_os = "macos")]
    let opener = "open";
    #[cfg(all(unix, not(target_os = "macos")))]
    let opener = "xdg-open";
    std::process::Command::new(opener).arg(&dir).spawn().map(|_| ()).map_err(|e| tr!(ko: "폴더를 열지 못했어요: {e}", en: "Couldn't open the folder: {e}"))
}

// ── 백업 되살리기와 복구 파일 ──

/// 보관 폴더 설정을 노트 파일 옆에도 적어 둔다(열 때, 바꿀 때, 되살린 뒤). 적지 못해도 일은 그대로 간다
pub(crate) fn note_keep_dir(n: &Notes) {
    let done = n.setting("keep_dir").map_err(|e| e.to_string()).and_then(|s| remember_keep_dir(&n.path, &s.unwrap_or_default()).map_err(|e| e.to_string()));
    if let Err(e) = done {
        log::write("오류", &format!("보관 폴더를 노트 파일 옆에 적지 못함: {e}"));
    }
}

/// 노트 파일을 열지 못했을 때(손상 등)도 보관 폴더를 정한다: 설정을 읽을 수 없으니 노트 파일 옆에 적어 둔 것
fn keep_dir_of(notes: &Result<Notes, String>) -> PathBuf {
    match notes {
        Ok(n) => n.keep_dir(),
        Err(_) => keep_dir_from(remembered_keep_dir(&user_file())),
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct BackupLine {
    name: String,
    /// 고친 때(1970-01-01부터 밀리초)와 크기(바이트)
    modified: i64,
    size: u64,
}

/// 백업 폴더의 사용자 데이터 백업들(자동·손으로·형식 올리기 전·되살리기 전), 최근 것부터
#[tauri::command(async)]
pub(crate) fn backup_list(state: tauri::State<State>) -> Vec<BackupLine> {
    let dir = keep_dir_of(&lock(&state.notes)).join("백업");
    let mut out: Vec<BackupLine> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let meta = e.metadata().ok()?;
            let modified = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis() as i64;
            (backup_name(&name) && meta.is_file()).then_some(BackupLine { name, modified, size: meta.len() })
        })
        .collect();
    out.sort_by_key(|a| std::cmp::Reverse(a.modified));
    out
}

/// 이 앱이 만든 사용자 데이터 백업의 이름(경로 없이)
fn backup_name(name: &str) -> bool {
    name.starts_with("Scriptura-노트-") && name.ends_with(".db") && !name.contains(['/', '\\'])
}

/// 백업 하나를 노트 파일로 되살린다(restore). 돌려주는 값 = 되살린 노트 수.
/// 화면은 쓰던 노트를 먼저 저장하고, 되살린 뒤 창을 다시 읽는다
#[tauri::command(async)]
pub(crate) fn user_restore(state: tauri::State<State>, name: String, stamp: String) -> Result<i64, String> {
    check_stamp(&stamp)?;
    let mut notes = lock(&state.notes);
    let dir = keep_dir_of(&notes).join("백업");
    let count = restore(&mut notes, &user_file(), &dir, &name, &stamp)?;
    if let Ok(n) = &*notes {
        note_keep_dir(n);
    }
    let prefs = shelf_prefs(&notes);
    drop(notes);
    *lock(&state.shelf) = prefs.clone();
    apply(&mut lock(&state.lib), &prefs);
    Ok(count)
}

/// 백업 name 을 노트 파일 자리에 놓고 다시 연다. 사본을 검사하고 지금 파일을 남긴 뒤에만 바꾸므로, 실패하면 그대로다
fn restore(notes: &mut Result<Notes, String>, user: &Path, dir: &Path, name: &str, stamp: &str) -> Result<i64, String> {
    if !backup_name(name) {
        return Err(tr!(ko: "{name}: 백업 파일 이름이 아니에요.", en: "{name}: not a backup file name."));
    }
    let src = dir.join(name);
    if !src.is_file() {
        return Err(tr!(ko: "{name}: 백업 파일이 없어요.", en: "{name}: the backup file isn't there."));
    }
    let copy = beside(user, ".restore");
    let _ = std::fs::remove_file(&copy);
    let ready = copy_file(&src, &copy).and_then(|()| check_user_file(&copy)).and_then(|count| keep_current(notes, user, dir, stamp).map(|()| count));
    let count = match ready {
        Ok(c) => c,
        Err(e) => {
            let _ = std::fs::remove_file(&copy);
            return Err(e);
        }
    };
    // 연결을 닫고 파일을 바꾼 뒤 다시 연다
    *notes = Err(tr!(ko: "노트 파일을 바꾸는 중이에요.", en: "The notes file is being replaced."));
    let swapped = replace_user_file(user, &copy);
    *notes = Notes::open(user);
    let _ = std::fs::remove_file(&copy);
    swapped?;
    notes.as_ref().map(|_| count).map_err(|e| e.clone())
}

/// 지금 노트 파일을 백업 폴더에 남긴다(되살리기를 되돌릴 수 있게). 열지 못한 파일은 WAL 과 함께 「손상」 이름으로 복사한다
/// (WAL 에 아직 옮기지 않은 글이 있을 수 있다)
fn keep_current(notes: &Result<Notes, String>, user: &Path, dir: &Path, stamp: &str) -> Result<(), String> {
    if let Ok(n) = notes {
        return n.backup_to(&dir.join(format!("Scriptura-노트-되살리기전-{stamp}.db")));
    }
    let kept = dir.join(format!("Scriptura-노트-손상-{stamp}.db"));
    std::fs::create_dir_all(dir).map_err(|e| no_folder(dir, e))?;
    for tail in ["", "-wal"] {
        let from = beside(user, tail);
        if from.exists() {
            copy_file(&from, &beside(&kept, tail))?;
        }
    }
    Ok(())
}

fn copy_file(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::copy(from, to).map(|_| ()).map_err(|e| {
        let p = to.display();
        tr!(ko: "{p}: 복사하지 못했어요 ({e})", en: "{p}: couldn't copy ({e})")
    })
}

#[derive(Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct Unsaved {
    /// 무엇의 글인지(노트 · 요 3:16 등)와 그 글
    what: String,
    text: String,
}

/// 저장하지 못한 글을 보관 폴더의 복구 폴더에 마크다운으로 남긴다(같은 stamp 면 덮어쓴다). 돌려주는 값 = 쓴 파일.
/// 노트 잠금을 쥐고 있어도 기다리지 않고, 그때는 노트 파일 옆에 적어 둔 보관 폴더를 쓴다
#[tauri::command(async)]
pub(crate) fn note_rescue(state: tauri::State<State>, items: Vec<Unsaved>, stamp: String, when: String) -> Result<String, String> {
    check_stamp(&stamp)?;
    let dir = match state.notes.try_lock() {
        Ok(g) => keep_dir_of(&g),
        Err(std::sync::TryLockError::Poisoned(p)) => keep_dir_of(&p.into_inner()),
        Err(std::sync::TryLockError::WouldBlock) => keep_dir_from(remembered_keep_dir(&user_file())),
    }
    .join("복구");
    let mut md = tr!(ko: "# 저장하지 못한 글\n\n남긴 때: {when}\n", en: "# Text that wasn't saved\n\nKept: {when}\n");
    for u in &items {
        md.push_str(&format!("\n## {}\n\n{}\n", u.what, u.text.trim_end()));
    }
    std::fs::create_dir_all(&dir).map_err(|e| no_folder(&dir, e))?;
    let file = dir.join(format!("Scriptura-복구-{stamp}.md"));
    write_atomic(&file, md.as_bytes()).map_err(|e| no_write(&file, e))?;
    Ok(file.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const BACKUP: &str = "Scriptura-노트-백업-1.db";

    fn body(n: &Result<Notes, String>) -> String {
        n.as_ref().unwrap().get("verse:43003016").unwrap().unwrap().body
    }

    /// 「백업한 노트」를 백업한 뒤 「나중 노트」로 고친 노트 파일. 돌려주는 값 = (시험 폴더, 노트 파일, 백업 폴더, 노트)
    fn setup() -> (tempfile::TempDir, PathBuf, PathBuf, Result<Notes, String>) {
        let d = tempfile::tempdir().unwrap();
        let (user, dir) = (d.path().join("user.db"), d.path().join("백업"));
        let n = Notes::open(&user).unwrap();
        n.save("verse:43003016", "", "백업한 노트").unwrap();
        n.backup_to(&dir.join(BACKUP)).unwrap();
        n.save("verse:43003016", "", "나중 노트").unwrap();
        (d, user, dir, Ok(n))
    }

    /// 자동 백업: 20시간에 한 번, 오래된 자동 백업만 지운다. 손으로 한 백업과 멈춘 백업의 조각은 세지 않는다
    #[test]
    fn auto_backup_is_daily_and_keeps_twenty() {
        let d = tempfile::tempdir().unwrap();
        let n = Notes::open(&d.path().join("user.db")).unwrap();
        n.set_setting("keep_dir", &d.path().join("보관").to_string_lossy()).unwrap();
        let dir = n.backup_dir();
        std::fs::create_dir_all(&dir).unwrap();
        let aged = |name: &str, hours: u64| {
            let f = std::fs::File::create(dir.join(name)).unwrap();
            f.set_modified(SystemTime::now() - Duration::from_secs(hours * 3600)).unwrap();
        };
        // 방금 한 손 백업과 조각이 있어도 자동 백업을 한다
        assert!(backup(&n, "1", false).unwrap().is_some());
        std::fs::write(dir.join(format!("{AUTO_PREFIX}0.db.part")), "").unwrap();
        for h in 1..=AUTO_KEEP as u64 {
            aged(&format!("{AUTO_PREFIX}지난-{h}.db"), 24 * h);
        }
        let made = backup(&n, "2", true).unwrap().unwrap();
        assert!(made.exists());
        assert_eq!(backups(&dir, true).len(), AUTO_KEEP);
        assert!(!dir.join(format!("{AUTO_PREFIX}지난-{AUTO_KEEP}.db")).exists());
        assert_eq!(backups(&dir, false).len(), AUTO_KEEP + 1);
        // 하루가 지나지 않았으면 하지 않는다
        assert_eq!(backup(&n, "3", true).unwrap(), None);
    }

    #[test]
    fn restore_keeps_the_current_notes() {
        let (_d, user, dir, mut notes) = setup();
        assert_eq!(restore(&mut notes, &user, &dir, BACKUP, "2"), Ok(1));
        assert_eq!(body(&notes), "백업한 노트");
        assert_eq!(restore(&mut notes, &user, &dir, "Scriptura-노트-되살리기전-2.db", "3"), Ok(1));
        assert_eq!(body(&notes), "나중 노트");
    }

    #[test]
    fn bad_backup_changes_nothing() {
        let (_d, user, dir, mut notes) = setup();
        std::fs::write(dir.join("Scriptura-노트-백업-9.db"), vec![7u8; 8192]).unwrap();
        for name in ["Scriptura-노트-백업-9.db", "Scriptura-노트-백업-없음.db", "../user.db"] {
            assert!(restore(&mut notes, &user, &dir, name, "2").is_err(), "{name}");
            assert_eq!(body(&notes), "나중 노트", "{name}");
        }
        assert!(!beside(&user, ".restore").exists());
    }

    /// 손상된 노트 파일의 WAL 을 남기지 못하면 되살리지 않는다(WAL 에만 있는 글을 지우지 않는다)
    #[test]
    fn damaged_file_is_kept_whole_or_not_replaced() {
        let (_d, user, dir, notes) = setup();
        drop(notes);
        let wal = beside(&user, "-wal");
        std::fs::write(&user, vec![7u8; 8192]).unwrap();
        std::fs::write(&wal, "아직 옮기지 않은 글").unwrap();
        let mut notes = Err("손상".to_string());
        // 그 이름의 폴더가 있어서 WAL 을 복사하지 못한다
        std::fs::create_dir_all(dir.join("Scriptura-노트-손상-2.db-wal")).unwrap();
        assert!(restore(&mut notes, &user, &dir, BACKUP, "2").is_err());
        assert_eq!(std::fs::read_to_string(&wal).unwrap(), "아직 옮기지 않은 글");
        assert!(notes.is_err());
        assert_eq!(restore(&mut notes, &user, &dir, BACKUP, "3"), Ok(1));
        assert_eq!(body(&notes), "백업한 노트");
        assert_eq!(std::fs::read_to_string(dir.join("Scriptura-노트-손상-3.db-wal")).unwrap(), "아직 옮기지 않은 글");
    }
}
