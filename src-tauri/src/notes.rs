//! 연구 노트 명령: 읽기, 쓰기, 목록, 태그

use crate::views::err;
use crate::{with_notes, State};
use scriptura_library::notes::{check_target, user_file, NoteLine, NoteRec};

#[tauri::command]
pub(crate) fn note_get(state: tauri::State<State>, target: String) -> Result<Option<NoteRec>, String> {
    check_target(&target)?;
    with_notes(&state, |n| n.get(&target).map_err(err))
}

#[tauri::command]
pub(crate) fn note_save(state: tauri::State<State>, target: String, label: String, body: String) -> Result<Option<NoteRec>, String> {
    with_notes(&state, |n| n.save(&target, &label, &body))
}

#[tauri::command(async)]
pub(crate) fn note_list(state: tauri::State<State>, query: String) -> Result<Vec<NoteLine>, String> {
    with_notes(&state, |n| n.list(&query).map_err(err))
}

#[tauri::command]
pub(crate) fn note_count(state: tauri::State<State>) -> Result<usize, String> {
    with_notes(&state, |n| n.count().map_err(err))
}

#[tauri::command]
pub(crate) fn note_verses(state: tauri::State<State>, book: u8, chapter: u16) -> Result<Vec<u16>, String> {
    with_notes(&state, |n| n.verses(book, chapter).map_err(err))
}

/// 서재 목차의 노트 표시: 자료 하나에서 노트가 있는 항목 키들
#[tauri::command]
pub(crate) fn note_items(state: tauri::State<State>, id: String) -> Result<Vec<String>, String> {
    with_notes(&state, |n| n.item_keys(&id).map_err(err))
}

#[tauri::command]
pub(crate) fn note_file() -> String {
    user_file().display().to_string()
}

#[tauri::command]
pub(crate) fn note_tags(state: tauri::State<State>) -> Result<Vec<(String, usize)>, String> {
    with_notes(&state, |n| n.tags().map_err(err))
}
