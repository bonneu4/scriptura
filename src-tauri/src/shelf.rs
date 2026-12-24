//! 자료 서가: 책 표, 성구 해석, 서가 읽기, 서재 정리(차례·선반·켜고 끄기·지우기), 자료 넣기

use crate::views::{err, LibraryView, Resolved, ShelfItem};
use crate::{lock, log, with_notes, State};
use scriptura_core::{parse, tr, verse_count, Book, ParseError, BOOKS};
use scriptura_library::notes::Notes;
use scriptura_library::{Kind, Library, Store, EXT};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use tauri::Manager;

#[tauri::command]
pub(crate) fn books() -> Vec<BookView> {
    BOOKS
        .iter()
        .map(|b| BookView { book: *b, verses: (1..=b.chapters).map(|c| verse_count(b.num, c).unwrap_or(0)).collect() })
        .collect()
}

/// 책 하나와 장마다의 절 수(기준 장절). 화면이 장의 마지막 절을 알려고 장을 읽지 않게
#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct BookView {
    #[serde(flatten)]
    pub(crate) book: Book,
    pub(crate) verses: Vec<u16>,
}

#[tauri::command]
pub(crate) fn resolve(input: String) -> Resolved {
    match parse(&input) {
        Ok(passage) => Resolved::Passage { full_label: passage.full_label(), passage },
        Err(ParseError::NotReference) => Resolved::Search { query: input.trim().to_string() },
        Err(ParseError::Invalid(message)) => Resolved::Invalid { message },
    }
}

pub(crate) fn library_view(lib: &Library, prefs: &ShelfPrefs) -> LibraryView {
    LibraryView {
        dir: lib.dir.display().to_string(),
        items: lib
            .stores
            .iter()
            .map(|s| ShelfItem {
                info: s.info.clone(),
                on: !lib.off.contains(&s.info.id),
                shelf: prefs.shelf.get(&s.info.id).cloned().unwrap_or_default(),
            })
            .collect(),
        problems: lib.problems.clone(),
        arranged: prefs.arranged,
        hue: prefs.hue.clone(),
    }
}

pub(crate) fn current_view(state: &State) -> LibraryView {
    let lib = lock(&state.lib);
    library_view(&lib, &lock(&state.shelf))
}

/// 서재 설정(사용자 데이터 파일의 "shelf"): 자료 순서, 끈 자료, 사용자가 옮긴 선반, 사용자가 고른 선반 색
#[derive(Serialize, Deserialize, Default, Clone)]
pub(crate) struct ShelfPrefs {
    #[serde(default)]
    pub(crate) order: Vec<String>,
    #[serde(default)]
    pub(crate) off: Vec<String>,
    /// 자료 ID → 선반 이름(자료에 적힌 갈래 대신 사용자가 옮긴 선반)
    #[serde(default)]
    pub(crate) shelf: BTreeMap<String, String>,
    /// 서재에서 차례를 정한 적이 있다. 없으면 서재는 책을 자료에 적힌 갈래 안 차례(series_order)로 꽂는다
    #[serde(default)]
    pub(crate) arranged: bool,
    /// 선반 이름 → 표지 색 이름(사용자가 고른 것만. 고르지 않은 선반의 색은 화면이 이름으로 정한다)
    #[serde(default)]
    pub(crate) hue: BTreeMap<String, String>,
}

pub(crate) fn shelf_prefs(notes: &Result<Notes, String>) -> ShelfPrefs {
    notes
        .as_ref()
        .ok()
        .and_then(|n| n.setting("shelf").ok().flatten())
        .and_then(|v| serde_json::from_str(&v).ok())
        .unwrap_or_default()
}

/// 서재 설정의 순서와 끈 자료를 서가에 적용한다. 켜고 끄기는 서재에 꽂히는 자료(글이 있는 것)만 한다
pub(crate) fn apply(lib: &mut Library, prefs: &ShelfPrefs) {
    let off: Vec<String> = prefs.off.iter().filter(|id| lib.get(id).is_some_and(Store::has_texts)).cloned().collect();
    lib.arrange(&prefs.order, &off);
}

pub(crate) fn load_library(dir: &Path, prefs: &ShelfPrefs) -> Library {
    let mut lib = Library::load(dir);
    apply(&mut lib, prefs);
    lib
}

pub(crate) fn reload(state: &State) {
    let dir = lock(&state.lib).dir.clone();
    let fresh = load_library(&dir, &lock(&state.shelf));
    *lock(&state.lib) = fresh;
}

#[tauri::command]
pub(crate) fn library(state: tauri::State<State>) -> LibraryView {
    current_view(&state)
}

#[tauri::command(async)]
pub(crate) fn reload_library(state: tauri::State<State>) -> LibraryView {
    reload(&state);
    current_view(&state)
}

// ── 자료 넣기 ──

#[derive(Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub(crate) struct ImportCheck {
    /// 검증한 폴더(manifest.json 을 골랐으면 그 폴더)
    pub(crate) dir: String,
    pub(crate) id: String,
    pub(crate) title: String,
    /// 오류가 있으면 없다
    pub(crate) kind: Option<Kind>,
    pub(crate) errors: Vec<String>,
    pub(crate) warnings: Vec<String>,
    pub(crate) notes: Vec<String>,
    /// 같은 ID 의 자료가 이미 서가에 있다(그 제목)
    pub(crate) exists: Option<String>,
    /// 서가에서 열지 못한 같은 이름의 파일이 있다(그 파일 이름)
    pub(crate) unopened: Option<String>,
}

/// 끌어다 놓은 것이 manifest.json 이면 그 폴더로
pub(crate) fn import_dir(dir: &str) -> PathBuf {
    let p = PathBuf::from(dir.trim().trim_matches('"'));
    if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("manifest.json")) && p.is_file() {
        return p.parent().map(|d| d.to_path_buf()).unwrap_or(p);
    }
    p
}

/// 무거운 일(검증, 자료 파일 쓰기)은 화면을 막지 않게 따로 돌린다
pub(crate) async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(err)?
}

/// 자료를 넣거나 받는 동안 쥔다(한 번에 하나만). 놓으면(실패하거나 멈춰도) 다시 넣을 수 있다
pub(crate) struct Importing(tauri::AppHandle);

impl Importing {
    pub(crate) fn begin(app: &tauri::AppHandle) -> Result<Importing, String> {
        if app.state::<State>().importing.swap(true, Ordering::SeqCst) {
            return Err(tr!(ko: "다른 자료를 넣는 중이에요.", en: "Other data is being added right now."));
        }
        Ok(Importing(app.clone()))
    }
}

impl Drop for Importing {
    fn drop(&mut self) {
        self.0.state::<State>().importing.store(false, Ordering::SeqCst);
    }
}

/// 자료를 넣을 파일과, 그 때문에 바뀌는 기존 자료. exists 나 unopened 가 있으면 바꾸기를 골라야 넣는다
pub(crate) struct ImportTarget {
    pub(crate) file: PathBuf,
    /// 열려 있는 같은 ID 자료의 제목
    pub(crate) exists: Option<String>,
    /// 서가에서 열지 못한 같은 이름 파일의 이름
    pub(crate) unopened: Option<String>,
}

impl ImportTarget {
    pub(crate) fn replaces(&self) -> bool {
        self.exists.is_some() || self.unopened.is_some()
    }
}

/// 같은 ID 의 자료가 열려 있으면 그 파일(이름이 ID 와 달라도)을 바꾼다.
/// 없으면 `{id}.scriptura` 에 쓰는데, 그 파일에 다른 ID 의 자료가 있으면 덮어쓰지 않고 오류로 한다
pub(crate) fn import_target(lib: &Library, id: &str) -> Result<ImportTarget, String> {
    if let Some(s) = lib.get(id) {
        return Ok(ImportTarget { file: s.path.clone(), exists: Some(s.info.title.clone()), unopened: None });
    }
    let name = format!("{id}.{}", EXT);
    let file = lib.dir.join(&name);
    // Windows 는 파일 이름의 대소문자를 가리지 않는다
    let same = |p: &Path| p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase() == name.to_lowercase());
    if let Some(s) = lib.stores.iter().find(|s| same(&s.path)) {
        let other = s.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let id = &s.info.id;
        return Err(tr!(
            ko: "'{other}' 파일에 ID가 '{id}'인 다른 자료가 들어 있어요. 그 파일 이름을 바꾸고 다시 넣으세요.",
            en: "The file '{other}' holds other data with the ID '{id}'. Rename that file and add again."
        ));
    }
    let unopened = file.exists().then(|| file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(name));
    Ok(ImportTarget { file, exists: None, unopened })
}

/// 중간 형식 폴더를 검증해 리포트를 보인다(아무것도 쓰지 않는다)
#[tauri::command]
pub(crate) async fn import_check(app: tauri::AppHandle, dir: String) -> Result<ImportCheck, String> {
    let dir = import_dir(&dir);
    blocking(move || {
        let (rep, prep) = scriptura_library::import::check(&dir);
        let (id, title, kind) = prep.map(|p| (p.manifest.id, p.manifest.title, Some(p.kind))).unwrap_or_default();
        let state = app.state::<State>();
        let mut errors = rep.errors;
        // 서가에서 열지 못한 파일(옛 형식 등)도 같은 이름으로 있으면 바꾸기를 골라야 넣을 수 있다
        let (exists, unopened) = if id.is_empty() {
            (None, None)
        } else {
            match import_target(&lock(&state.lib), &id) {
                Ok(t) => (t.exists, t.unopened),
                Err(e) => {
                    errors.push(e);
                    (None, None)
                }
            }
        };
        Ok(ImportCheck {
            dir: dir.display().to_string(),
            id,
            title,
            kind,
            errors,
            warnings: rep.warnings,
            notes: rep.notes,
            exists,
            unopened,
        })
    })
    .await
}

/// 검증을 다시 하고 자료 파일을 만든다. 경고가 있으면 confirm, 같은 ID 가 있으면 replace 가 있어야 한다
#[tauri::command]
pub(crate) async fn import_run(app: tauri::AppHandle, dir: String, confirm: bool, replace: bool) -> Result<LibraryView, String> {
    let dir = import_dir(&dir);
    let busy = Importing::begin(&app)?;
    blocking(move || {
        let _busy = busy;
        let state = app.state::<State>();
        add_data(&state, &dir, confirm, replace)?;
        Ok(current_view(&state))
    })
    .await
}

fn add_data(state: &State, dir: &Path, confirm: bool, replace: bool) -> Result<(), String> {
    let (rep, prep) = scriptura_library::import::check(dir);
    let prep = prep.ok_or_else(|| {
        let first = rep.errors.first().cloned().unwrap_or_default();
        tr!(ko: "오류가 있어 넣지 않았어요: {first}", en: "Not added because of errors: {first}")
    })?;
    if !rep.warnings.is_empty() && !confirm {
        return Err(tr!(ko: "경고를 확인해야 넣을 수 있어요.", en: "Confirm the warnings to add it."));
    }
    let file = {
        let mut lib = lock(&state.lib);
        let id = &prep.manifest.id;
        let target = import_target(&lib, id)?;
        if target.replaces() {
            if !replace {
                return Err(tr!(ko: "'{id}' 자료가 이미 있어요. 바꾸려면 바꾸기를 고르세요.", en: "'{id}' is already in the library. Choose Replace to replace it."));
            }
            // 열려 있는 자료 파일을 닫아야 바꿀 수 있다
            lib.stores.retain(|s| s.path != target.file);
        }
        target.file
    };
    let written = scriptura_library::import::write(&prep, &file, replace);
    // 성공하든 실패하든 서가를 다시 읽는다(실패하면 옛 파일이 그대로 다시 열린다)
    reload(state);
    written
}

fn save_prefs(state: &State, prefs: ShelfPrefs) -> Result<(), String> {
    let v = serde_json::to_string(&prefs).map_err(err)?;
    with_notes(state, |n| n.set_setting("shelf", &v).map_err(err))?;
    *lock(&state.shelf) = prefs;
    Ok(())
}

/// 서재 정리: 자료 순서, 끈 자료, 옮긴 선반(빈 이름은 자료에 적힌 갈래로 되돌린다), 선반 색(빈 이름은 기본 색으로 되돌린다)을 바꾸고 저장한다
#[tauri::command]
pub(crate) fn shelf_set(state: tauri::State<State>, order: Vec<String>, off: Vec<String>, shelf: BTreeMap<String, String>, arranged: bool, hue: BTreeMap<String, String>) -> Result<LibraryView, String> {
    let trimmed = |m: BTreeMap<String, String>| -> BTreeMap<String, String> { m.into_iter().map(|(k, v)| (k, v.trim().to_string())).filter(|(_, v)| !v.is_empty()).collect() };
    let prefs = ShelfPrefs { order, off, shelf: trimmed(shelf), arranged, hue: trimmed(hue) };
    save_prefs(&state, prefs.clone())?;
    apply(&mut lock(&state.lib), &prefs);
    Ok(current_view(&state))
}

/// 서재에서 자료 하나를 지운다: 자료 파일을 닫고 휴지통으로 옮긴다(되살릴 수 있다). 그 자료에 단 노트는 그대로 둔다
#[tauri::command]
pub(crate) async fn shelf_delete(app: tauri::AppHandle, id: String) -> Result<LibraryView, String> {
    blocking(move || {
        let state = app.state::<State>();
        if state.importing.load(Ordering::SeqCst) {
            return Err(tr!(ko: "자료를 넣는 중이에요. 다 넣은 뒤 지우세요.", en: "Data is being added. Remove it after that's done."));
        }
        let trashed = {
            let mut lib = lock(&state.lib);
            let s = lib.need(&id)?;
            if !s.has_texts() {
                let t = &s.info.title;
                return Err(tr!(ko: "'{t}' 자료는 서재의 책이 아니라 지우지 않아요.", en: "'{t}' isn't a library book, so it can't be removed."));
            }
            let path = s.path.clone();
            // 열린 자료 파일을 닫아야 옮길 수 있다
            lib.stores.retain(|s| s.info.id != id);
            trash::delete(&path).map_err(|e| tr!(ko: "휴지통으로 옮기지 못했어요: {e}", en: "Couldn't move it to the trash: {e}"))
        };
        // 옮겼으면 서재 설정에서도 뺀다. 옮기지 못했으면 서가를 다시 읽어 그 자료를 다시 연다
        if trashed.is_ok() {
            let mut prefs = lock(&state.shelf).clone();
            prefs.order.retain(|x| *x != id);
            prefs.off.retain(|x| *x != id);
            prefs.shelf.remove(&id);
            // 자료 파일은 이미 옮겼다. 설정을 저장하지 못해도(노트 파일 손상 등) 지운 것으로 알린다
            if let Err(e) = save_prefs(&state, prefs.clone()) {
                log::write("오류", &format!("{id}: 지운 자료를 서재 설정에서 빼지 못함: {e}"));
                *lock(&state.shelf) = prefs;
            }
        }
        reload(&state);
        trashed.map(|()| current_view(&state))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{make, source, state};

    const VERSE: &str = r#"{"ref":"JHN 1:1","text":"새 본문"}"#;

    fn text(state: &State) -> String {
        lock(&state.lib).get("krv").unwrap().verse(43001001).unwrap().unwrap().text
    }

    /// 넣기: 경고는 확인해야, 같은 자료는 바꾸기를 골라야 넣는다. 넣지 않으면 서가의 자료가 열린 채 그대로다
    #[test]
    fn add_data_asks_before_replacing() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), "krv", "krv.scriptura");
        let state = state(dir.path());
        let src = source(dir.path(), "krv", &[VERSE]);
        let old = "태초에 말씀이 계시니라";
        // 요한복음의 나머지 절이 없다는 경고가 있다
        assert!(add_data(&state, &src, false, true).unwrap_err().contains("경고"));
        assert!(add_data(&state, &src, true, false).unwrap_err().contains("이미 있어요"));
        assert_eq!(text(&state), old);
        add_data(&state, &src, true, true).unwrap();
        assert_eq!(text(&state), "새 본문");
        let bad = source(dir.path(), "bad", &["{"]);
        assert!(add_data(&state, &bad, true, true).unwrap_err().contains("오류가 있어"));
        assert_eq!(lock(&state.lib).stores.len(), 1);
    }

    /// 자료 파일을 쓰지 못하면 옛 자료가 다시 열린다
    #[test]
    fn failed_write_keeps_the_old_data_open() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), "krv", "krv.scriptura");
        let state = state(dir.path());
        let src = source(dir.path(), "krv", &[VERSE]);
        // 만드는 중인 파일의 이름을 폴더가 차지했다
        std::fs::create_dir_all(dir.path().join("shelf").join("krv.building").join("x")).unwrap();
        assert!(add_data(&state, &src, true, true).is_err());
        assert_eq!(text(&state), "태초에 말씀이 계시니라");
    }

    /// 같은 ID 의 자료 파일 이름이 ID 와 달라도 그 파일을 바꾼다(두 벌이 생기지 않는다)
    #[test]
    fn replace_uses_open_file() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        make(d, "kjv", "kjv-old.scriptura");
        let lib = Library::load(&d.join("shelf"));
        let t = import_target(&lib, "kjv").unwrap();
        assert_eq!(t.file, d.join("shelf").join("kjv-old.scriptura"));
        assert_eq!(t.exists.as_deref(), Some("kjv 제목"));
    }

    /// `{id}.scriptura` 에 다른 ID 의 자료가 열려 있으면 덮어쓰지 않는다
    #[test]
    fn other_id_in_file_is_error() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        make(d, "kjv", "Foo.scriptura");
        let lib = Library::load(&d.join("shelf"));
        let e = import_target(&lib, "foo").err().unwrap();
        assert!(e.contains("'Foo.scriptura'") && e.contains("'kjv'"), "{e}");
    }

    /// 서재 설정의 끈 자료는 서재의 자료만 끈다(역본은 늘 켜져 있다)
    #[test]
    fn off_only_for_shelf_kinds() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        make(d, "kjv", "kjv.scriptura");
        let mut lib = Library::load(&d.join("shelf"));
        apply(&mut lib, &ShelfPrefs { off: vec!["kjv".into()], ..Default::default() });
        assert!(lib.off.is_empty());
    }

    /// 열지 못한 파일은 바꾸기를 골라야 하는 기존 파일로 본다
    #[test]
    fn unopened_file_needs_replace() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("shelf")).unwrap();
        std::fs::write(d.join("shelf").join("foo.scriptura"), "옛 형식").unwrap();
        let lib = Library::load(&d.join("shelf"));
        assert_eq!(lib.problems.len(), 1);
        let t = import_target(&lib, "foo").unwrap();
        assert_eq!(t.file, d.join("shelf").join("foo.scriptura"));
        assert_eq!((t.exists, t.unopened.as_deref()), (None, Some("foo.scriptura")));
        let t = import_target(&lib, "bar").unwrap();
        assert!(!t.replaces());
    }
}
