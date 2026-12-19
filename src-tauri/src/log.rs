//! 기록(로그): 오류와 멈춤(panic)을 앱 데이터 폴더의 logs/scriptura.log 에 한 줄씩 남긴다. 밖으로 보내지 않는다.
//! 파일이 1MB 를 넘으면 scriptura.1.log 로 돌리고 새로 쓴다(둘만 남는다).
//! 폴더는 사용자 데이터 파일 옆(SCRIPTURA_USER 를 주면 그 옆: 시험 때 실제 폴더에 쓰지 않는다).

use scriptura_library::notes::{user_file, utc_stamp};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

const MAX: u64 = 1024 * 1024;
static LOCK: Mutex<()> = Mutex::new(());

pub(crate) fn log_dir() -> PathBuf {
    user_file().parent().map(|p| p.join("logs")).unwrap_or_else(|| PathBuf::from("logs"))
}

/// 한 줄 남긴다. 기록하지 못해도 앱은 그대로 간다
pub(crate) fn write(level: &str, msg: &str) {
    let _g = LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = log_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let file = dir.join("scriptura.log");
    if std::fs::metadata(&file).is_ok_and(|m| m.len() > MAX) {
        let _ = std::fs::rename(&file, dir.join("scriptura.1.log"));
    }
    let one_line = msg.replace('\r', "").replace('\n', " ⏎ ");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&file) {
        let _ = writeln!(f, "{} {level} {one_line}", utc_stamp());
    }
}

/// 멈춤(panic)을 기록한 뒤 원래 처리(콘솔에 쓰기)를 한다
pub(crate) fn hook_panics() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let at = info.location().map(|l| format!(" ({}:{})", l.file(), l.line())).unwrap_or_default();
        let what = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "알 수 없는 멈춤".into());
        write("멈춤", &format!("{what}{at}"));
        default(info);
    }));
}

/// 화면의 오류(처리하지 못한 오류, 실패 알림)를 기록한다. 너무 긴 글은 자른다
#[tauri::command(async)]
pub(crate) fn log_write(level: String, msg: String) {
    let level = if level == "오류" { "화면오류" } else { "화면알림" };
    let msg: String = msg.chars().take(4000).collect();
    write(level, &msg);
}
