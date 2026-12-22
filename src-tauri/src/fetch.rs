//! 자료 받기: 목록을 받고, 고른 자료 파일을 서가에 받는다. 인터넷을 쓰는 곳은 여기뿐이고, 자료 받기 화면이 부를 때만 쓴다.
//! 목록을 읽고 견주고 확인하는 규칙은 crates/library/src/catalog.rs

use crate::shelf::{blocking, current_view, import_target, reload, Importing};
use crate::views::LibraryView;
use crate::{lock, log, State};
use scriptura_core::tr;
use scriptura_library::catalog::{self as list, Item, Status};
use scriptura_library::files::put_in_place;
use serde::Serialize;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{Emitter, Manager};

/// 목록 주소. 시험할 때는 SCRIPTURA_CATALOG 로 바꾼다
const CATALOG_URL: &str = "https://raw.githubusercontent.com/bonneu4/scriptura-data/main/catalog.json";

#[derive(Default)]
pub(crate) struct Fetch {
    /// 마지막으로 받은 목록(화면은 ID 로만 고른다)
    items: Mutex<Vec<Item>>,
    cancel: AtomicBool,
}

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct CatalogLine {
    #[serde(flatten)]
    item: Item,
    status: Status,
}

/// 받는 중(화면에 'fetch' 이벤트로)
#[derive(Serialize, Clone)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct Progress<'a> {
    id: &'a str,
    done: u64,
    total: u64,
}

fn no_net() -> String {
    tr!(ko: "자료를 받지 못했어요. 인터넷 연결을 보고 다시 해 보세요.", en: "Couldn't download the data. Check your internet connection and try again.")
}
fn no_list() -> String {
    tr!(ko: "자료 목록을 받지 못했어요. 인터넷 연결을 보고 다시 해 보세요.", en: "Couldn't get the data list. Check your internet connection and try again.")
}
fn no_disk() -> String {
    tr!(ko: "받은 자료를 디스크에 쓰지 못했어요. 빈자리가 있는지 보고 다시 받아 주세요.", en: "Couldn't write the downloaded data to disk. Check there's free space and download again.")
}

fn get(url: &str) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .user_agent("Scriptura")
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_recv_response(Some(Duration::from_secs(20)))
        .timeout_recv_body(Some(Duration::from_secs(30 * 60)))
        .build()
        .into();
    agent.get(url).call()
}

/// 화면에는 화면 언어의 글(msg), 원래 글은 기록에
fn fail<E: std::fmt::Display>(msg: String) -> impl Fn(E) -> String {
    move |e| {
        log::write("오류", &format!("자료 받기: {e}"));
        msg.clone()
    }
}

/// 목록을 받아 서가와 견준 상태를 붙인다
#[tauri::command]
pub(crate) async fn catalog(app: tauri::AppHandle) -> Result<Vec<CatalogLine>, String> {
    blocking(move || {
        let url = std::env::var("SCRIPTURA_CATALOG").unwrap_or_else(|_| CATALOG_URL.into());
        let text = get(&url).and_then(|mut r| r.body_mut().read_to_string()).map_err(fail(no_list()))?;
        let items = list::parse(&text)?;
        let version = app.package_info().version.to_string();
        let state = app.state::<State>();
        let lib = lock(&state.lib);
        let lines = items
            .iter()
            .map(|i| {
                let installed = lib.get(&i.id).map(|s| s.info.made.as_str());
                let unopened = import_target(&lib, &i.id).is_ok_and(|t| t.unopened.is_some());
                CatalogLine { item: i.clone(), status: list::status(i, installed, unopened, &version) }
            })
            .collect();
        *lock(&app.state::<Fetch>().items) = items;
        Ok(lines)
    })
    .await
}

/// 지난번에 받다 멈춘 조각을 지운다(받는 중이 아닐 때만 부른다)
fn clean_parts(dir: &Path) {
    let Ok(d) = std::fs::read_dir(dir) else { return };
    for p in d.flatten().map(|e| e.path()) {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if name.ends_with(".gz.part") || name.ends_with(".scriptura.part") {
            let _ = std::fs::remove_file(&p);
        }
    }
}

/// url 을 to 에 받는다. 그만두었으면 false
fn download(app: &tauri::AppHandle, item: &Item, to: &Path) -> Result<bool, String> {
    let cancel = &app.state::<Fetch>().cancel;
    let emit = |done| {
        let _ = app.emit("fetch", Progress { id: &item.id, done, total: item.size });
    };
    emit(0);
    let res = get(&item.url).map_err(fail(no_net()))?;
    let mut body = res.into_body().into_reader();
    let mut out = std::fs::File::create(to).map_err(fail(no_disk()))?;
    let mut buf = vec![0; 1 << 16];
    let mut done = 0u64;
    let mut told = Instant::now();
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Ok(false);
        }
        let n = body.read(&mut buf).map_err(fail(no_net()))?;
        if n == 0 {
            break;
        }
        done += n as u64;
        // 목록보다 크면 다른 파일이다. 끝까지 받지 않는다
        if done > item.size {
            return Err(fail(tr!(ko: "받은 파일이 목록과 달라요. 잠시 뒤 다시 받아 주세요.", en: "The downloaded file doesn't match the list. Download it again later."))(format!("{}: 목록보다 큼", item.id)));
        }
        out.write_all(&buf[..n]).map_err(fail(no_disk()))?;
        if told.elapsed() >= Duration::from_millis(100) {
            told = Instant::now();
            emit(done);
        }
    }
    emit(done);
    Ok(true)
}

/// 확인한 새 파일(part)을 서가에 놓는다. 같은 자료가 있으면 옛 파일은 휴지통으로
fn place(state: &State, item: &Item, part: &Path, replace: bool) -> Result<(), String> {
    let mut lib = lock(&state.lib);
    let target = import_target(&lib, &item.id)?;
    if target.replaces() {
        if !replace {
            let t = &item.title;
            return Err(tr!(ko: "'{t}' 자료가 이미 있어요. 목록을 다시 열어 주세요.", en: "'{t}' is already in the library. Open the list again."));
        }
        // 열려 있는 자료 파일을 닫아야 옮길 수 있다
        lib.stores.retain(|s| s.path != target.file);
        if target.file.exists() {
            trash::delete(&target.file).map_err(fail(tr!(ko: "지금 자료를 휴지통으로 옮기지 못했어요.", en: "Couldn't move the current data to the trash.")))?;
        }
    }
    let moved = if target.replaces() {
        tr!(ko: "새 자료를 서가에 넣지 못했어요. 지금 자료는 휴지통에 있어요.", en: "Couldn't add the new data to the library. The current data is in the trash.")
    } else {
        tr!(ko: "새 자료를 서가에 넣지 못했어요.", en: "Couldn't add the new data to the library.")
    };
    put_in_place(part, &target.file).map_err(fail(moved))
}

fn run(app: &tauri::AppHandle, item: &Item, replace: bool) -> Result<Option<LibraryView>, String> {
    let state = app.state::<State>();
    let dir = {
        let lib = lock(&state.lib);
        // 받기 전에 본다: 바꾸기를 고르지 않았는데 이미 있으면 받지 않는다
        if import_target(&lib, &item.id)?.replaces() && !replace {
            let t = &item.title;
            return Err(tr!(ko: "'{t}' 자료가 이미 있어요. 목록을 다시 열어 주세요.", en: "'{t}' is already in the library. Open the list again."));
        }
        lib.dir.clone()
    };
    std::fs::create_dir_all(&dir).map_err(fail(no_disk()))?;
    clean_parts(&dir);
    let gz = dir.join(format!("{}.gz.part", item.id));
    let part = dir.join(format!("{}.scriptura.part", item.id));
    let res = download(app, item, &gz).and_then(|got| {
        if !got {
            return Ok(None);
        }
        list::unpack(&gz, &part, item)?;
        let placed = place(&state, item, &part, replace);
        // 성공하든 실패하든 서가를 다시 읽는다(닫은 자료가 남아 있으면 다시 열린다)
        reload(&state);
        placed.map(|()| Some(current_view(&state)))
    });
    let _ = std::fs::remove_file(&gz);
    let _ = std::fs::remove_file(&part);
    res
}

/// 목록의 자료 하나를 받는다. 자료 넣기와 함께 한 번에 하나만. 돌려주는 값이 없으면 그만둔 것
#[tauri::command]
pub(crate) async fn fetch_start(app: tauri::AppHandle, id: String, replace: bool) -> Result<Option<LibraryView>, String> {
    let item = lock(&app.state::<Fetch>().items).iter().find(|i| i.id == id).cloned().ok_or_else(|| tr!(ko: "자료 목록을 다시 열어 주세요.", en: "Open the data list again."))?;
    if !list::readable(&item, &app.package_info().version.to_string()) {
        return Err(tr!(ko: "앱을 새 판으로 올려야 받을 수 있어요.", en: "Update the app to download this."));
    }
    let busy = Importing::begin(&app)?;
    app.state::<Fetch>().cancel.store(false, Ordering::SeqCst);
    blocking(move || {
        let _busy = busy;
        run(&app, &item, replace)
    })
    .await
}

#[tauri::command]
pub(crate) fn fetch_cancel(app: tauri::AppHandle) {
    app.state::<Fetch>().cancel.store(true, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{make, state};
    use scriptura_library::Library;

    fn item(id: &str) -> Item {
        serde_json::from_value(serde_json::json!({
            "id": id, "title": "시험", "kind": "역본", "language": "ko", "made": "2026-12-01", "source": "", "license": "",
            "format": "scriptura/1", "size": 1, "sha256": "", "url": "",
        }))
        .unwrap()
    }

    /// 받은 자료를 놓는다. 같은 자료가 있는데 바꾸기를 고르지 않았으면 있는 자료를 건드리지 않는다
    #[test]
    fn place_does_not_replace_silently() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), "krv", "krv.scriptura");
        let shelf = dir.path().join("shelf");
        let part = shelf.join("new.part");
        std::fs::copy(shelf.join("krv.scriptura"), &part).unwrap();
        let state = state(dir.path());
        assert!(place(&state, &item("krv"), &part, false).unwrap_err().contains("이미 있어요"));
        assert!(part.exists() && lock(&state.lib).get("krv").is_some());
        place(&state, &item("kjv"), &part, false).unwrap();
        assert!(!part.exists() && shelf.join("kjv.scriptura").exists());
    }

    /// 멈춘 조각만 치운다
    #[test]
    fn only_leftover_parts_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), "krv", "krv.scriptura");
        let shelf = dir.path().join("shelf");
        for f in ["a.gz.part", "a.scriptura.part", "메모.part"] {
            std::fs::write(shelf.join(f), "").unwrap();
        }
        clean_parts(&shelf);
        let mut left: Vec<String> = std::fs::read_dir(&shelf).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left, ["krv.scriptura", "메모.part"]);
        assert_eq!(Library::load(&shelf).stores.len(), 1);
    }
}
