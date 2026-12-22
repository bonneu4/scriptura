//! Scriptura 앱 틀: 화면(src/)이 부르는 명령을 코어(crates/core)와 자료(crates/library)에 잇는다.
//!
//! 명령 모듈: notes(노트) · keep(보관·백업) · collect(모음) · shelf(서가·자료 넣기) · fetch(자료 받기)
//! · text(본문·절 연구·주석) · entries(사전·문헌 항목) · search(검색·단어 연구) · log(기록). 화면에 넘기는 모양은 views.

#[cfg(all(test, feature = "bindings"))]
mod bindings;
mod collect;
mod entries;
mod fetch;
mod keep;
mod log;
mod notes;
mod search;
mod shelf;
mod text;
#[cfg(test)]
mod testing;
mod views;
mod winstate;

use scriptura_core::tr;
use scriptura_library::notes::{user_file, Notes};
use scriptura_library::{fill_empty_library, library_dir, Library};
use serde::Serialize;
use shelf::ShelfPrefs;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, MutexGuard, PoisonError};
use tauri::{Emitter, Manager};

struct State {
    lib: Mutex<Library>,
    /// 사용자 데이터(연구 노트). 열지 못했으면 그 까닭
    notes: Mutex<Result<Notes, String>>,
    /// 서재 설정(순서, 끈 자료, 옮긴 선반). 사용자 데이터 파일에도 저장한다
    shelf: Mutex<ShelfPrefs>,
    /// 자료를 넣거나 받는 중(한 번에 하나만. shelf::Importing 이 켜고 끈다)
    importing: AtomicBool,
}

/// 잠금을 잡는다. 다른 명령이 잠금을 쥔 채 멈췄어도(깨진 잠금) 그대로 쓴다:
/// 자료는 읽기만 하고 노트는 SQLite 트랜잭션이 지키므로, 깨진 잠금 때문에 그 뒤 모든 명령을 멈출 까닭이 없다
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn with_notes<T>(state: &State, f: impl FnOnce(&Notes) -> Result<T, String>) -> Result<T, String> {
    let guard = lock(&state.notes);
    let notes = guard.as_ref().map_err(|e| tr!(ko: "노트 파일을 열지 못했어요: {e}", en: "Couldn't open the notes file: {e}"))?;
    f(notes)
}

#[derive(Serialize, Default, Clone)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
struct Startup {
    go: Option<String>,
    versions: Option<Vec<String>>,
}

/// 화면 언어를 적어 두는 파일(사용자 데이터 파일 옆). 화면이 뜨기 전에 만드는 글(노트 파일을 열지 못한 까닭 등)에 쓴다
fn lang_file() -> std::path::PathBuf {
    user_file().with_file_name("lang.txt")
}

/// 돌려주는 값 = 언어가 바뀌었나(바뀌었으면 화면이 자료 서가를 다시 읽어 열지 못한 파일의 글도 새 언어로 받는다)
#[tauri::command]
fn set_lang(lang: String) -> Result<bool, String> {
    let l = scriptura_core::Lang::from_code(&lang).ok_or_else(|| format!("unknown language: {lang}"))?;
    let changed = scriptura_core::lang() != l;
    scriptura_core::set_lang(l);
    if std::fs::read_to_string(lang_file()).ok().as_deref() != Some(lang.as_str()) {
        if let Err(e) = scriptura_library::files::write_atomic(&lang_file(), lang.as_bytes()) {
            log::write("오류", &format!("화면 언어를 적지 못함: {e}"));
        }
    }
    Ok(changed)
}

#[tauri::command]
fn startup() -> Startup {
    parse_args(std::env::args().skip(1))
}

/// 명령줄 옵션(--go, --versions). 앱 이름은 뺀 것을 받는다
fn parse_args(args: impl IntoIterator<Item = String>) -> Startup {
    let mut s = Startup::default();
    let mut args = args.into_iter();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--go" => s.go = args.next(),
            "--versions" => s.versions = args.next().map(|v| v.split(',').map(|x| x.trim().to_string()).collect()),
            _ => {}
        }
    }
    s
}

/// 설치 파일에 함께 넣은 자료의 폴더(자료 없이 만들었으면 그 폴더가 없다. tauri.data.conf.json)
const BUNDLED: &str = "data";

/// 처음 열 때 서가가 비어 있으면 설치 파일의 자료로 채운다. 채우지 못했으면 화면에 보일 글
fn first_library(ctx: &tauri::Context) -> Option<String> {
    let dir = tauri::utils::platform::resource_dir(ctx.package_info(), &tauri::utils::Env::default()).ok()?;
    let e = fill_empty_library(&dir.join(BUNDLED), &library_dir()).err()?;
    log::write("오류", &format!("설치 파일의 자료를 서가에 넣지 못함: {e}"));
    Some(tr!(
        ko: "함께 설치한 자료를 서가에 넣지 못했어요. 디스크에 빈자리가 있는지 보고 앱을 다시 열어 주세요.",
        en: "Couldn't add the bundled data to the library. Check there's free disk space and open the app again."
    ))
}

/// 노트 파일과 자료 서가를 연다. trouble = 서가를 채우지 못한 까닭(열지 못한 파일과 함께 보인다)
fn open_state(trouble: Option<String>) -> State {
    let notes = Notes::open(&user_file());
    match &notes {
        Ok(n) => keep::note_keep_dir(n),
        Err(e) => log::write("오류", &format!("노트 파일을 열지 못함: {e}")),
    }
    let shelf = shelf::shelf_prefs(&notes);
    let mut lib = shelf::load_library(&library_dir(), &shelf);
    lib.problems.extend(trouble);
    State { lib: Mutex::new(lib), shelf: Mutex::new(shelf), notes: Mutex::new(notes), importing: AtomicBool::new(false) }
}

pub fn run() {
    log::hook_panics();
    scriptura_library::set_error_log(|raw| log::write("오류", raw));
    if let Some(l) = std::fs::read_to_string(lang_file()).ok().and_then(|c| scriptura_core::Lang::from_code(c.trim())) {
        scriptura_core::set_lang(l);
    }
    let mut app = tauri::Builder::default();
    // 앱은 하나만 뜬다(둘이 같은 user.db에 쓰면 노트를 덮어쓴다). 또 띄우면 옵션(--go 등)을 열린 창에 넘기고 닫는다.
    // 시험 때(SCRIPTURA_USER)는 끈다: 앱 식별자로 구분해서 실제 앱으로 넘어간다. 이것을 시험할 때만 SCRIPTURA_SINGLE로 켠다.
    if std::env::var_os("SCRIPTURA_USER").is_none() || std::env::var_os("SCRIPTURA_SINGLE").is_some() {
        app = app.plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
            let _ = app.emit("startup", parse_args(argv.into_iter().skip(1)));
        }));
    }
    let ctx = tauri::generate_context!();
    app = app.manage(fetch::Fetch::default());
    app.manage(open_state(first_library(&ctx)))
        .setup(|app| {
            if let Some(w) = app.get_webview_window("main") {
                winstate::restore(&w);
            }
            Ok(())
        })
        .on_window_event(|w, e| {
            if let tauri::WindowEvent::CloseRequested { .. } = e {
                winstate::save(w);
            }
        })
        .invoke_handler(tauri::generate_handler![
            shelf::books, shelf::resolve, shelf::library, shelf::reload_library, shelf::shelf_set, shelf::shelf_delete, shelf::import_check, shelf::import_run,
            text::chapter, search::search, search::search_docs, text::verse, entries::lookup, entries::strong_find, entries::entry, entries::toc,
            entries::toc_groups, entries::toc_read, entries::media, text::intro, text::note_item, text::comment_verses, text::peek,
            search::word_study, notes::note_get, notes::note_save, notes::note_list, notes::note_count, notes::note_verses, notes::note_items, notes::note_file,
            notes::note_tags, keep::keep_get, keep::keep_set, keep::note_export, keep::user_backup, keep::keep_open,
            keep::backup_list, keep::user_restore, keep::note_rescue, log::log_write,
            collect::collect_list, collect::collect_open, collect::collect_new, collect::collect_rename, collect::collect_delete,
            collect::collect_add, collect::collect_items, collect::collect_place, collect::collect_remove,
            collect::collect_memo, collect::collect_markdown, collect::collect_export, startup, set_lang, fetch::catalog, fetch::fetch_start, fetch::fetch_cancel
        ])
        .run(ctx)
        .expect("Scriptura 를 시작하지 못했다");
}
