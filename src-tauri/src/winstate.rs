//! 창 크기·자리·최대화 기억. 닫을 때 사용자 데이터 파일 옆 window.json 에 쓰고, 열 때 되돌린 뒤 창을 보인다
//! (창은 숨긴 채 만든다: tauri.conf.json 의 visible = false. 화면이 뜨기 전에 자리를 잡아 튀지 않게).
//! 기억한 자리가 지금 모니터들 밖이면(모니터를 뺐을 때) 크기만 되돌리고 자리는 기본(가운데)으로 둔다.

use scriptura_library::notes::user_file;
use serde::{Deserialize, Serialize};
use tauri::{PhysicalPosition, PhysicalSize, Runtime, WebviewWindow, Window};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
struct Geo {
    /// 최대화하지 않았을 때의 바깥 자리와 안 크기(물리 화소). 크기가 0이면 아직 모른다(처음부터 최대화한 채 닫았다)
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    max: bool,
}

fn file() -> std::path::PathBuf {
    user_file().with_file_name("window.json")
}

fn read() -> Option<Geo> {
    serde_json::from_str(&std::fs::read_to_string(file()).ok()?).ok()
}

/// 창의 윗부분(머리 줄)이 어느 모니터 안에 충분히 보이는가
fn visible_on(g: &Geo, monitors: &[(i32, i32, u32, u32)]) -> bool {
    monitors.iter().any(|&(mx, my, mw, mh)| {
        let (right, bottom) = (mx + mw as i32, my + mh as i32);
        g.x + 120 <= right && g.x + g.w as i32 >= mx + 120 && g.y >= my - 8 && g.y + 40 <= bottom
    })
}

/// 열 때: 기억한 크기·자리·최대화를 되돌리고 창을 보인다(무엇이 실패해도 창은 보인다)
pub(crate) fn restore<R: Runtime>(w: &WebviewWindow<R>) {
    if let Some(g) = read() {
        let monitors: Vec<_> = w
            .available_monitors()
            .unwrap_or_default()
            .iter()
            .map(|m| (m.position().x, m.position().y, m.size().width, m.size().height))
            .collect();
        if g.w > 0 && g.h > 0 {
            let _ = w.set_size(PhysicalSize::new(g.w, g.h));
            if visible_on(&g, &monitors) {
                let _ = w.set_position(PhysicalPosition::new(g.x, g.y));
            }
        }
        if g.max {
            let _ = w.maximize();
        }
    }
    let _ = w.show();
}

/// 최대화한 채 닫을 때 적을 것: 그 전 크기·자리(지난 기록)에 최대화만. 지난 기록이 없으면 크기는 0(열 때 기본 크기)
fn maximized(old: Option<Geo>) -> Geo {
    Geo { max: true, ..old.unwrap_or(Geo { x: 0, y: 0, w: 0, h: 0, max: true }) }
}

/// 닫을 때: 최대화했으면 그 전 크기·자리(지난 기록)는 두고 최대화만 적는다. 최소화된 채면 적지 않는다
pub(crate) fn save<R: Runtime>(w: &Window<R>) {
    if w.is_minimized().unwrap_or(true) {
        return;
    }
    let max = w.is_maximized().unwrap_or(false);
    let g = if max {
        maximized(read())
    } else {
        let (Ok(p), Ok(s)) = (w.outer_position(), w.inner_size()) else { return };
        Geo { x: p.x, y: p.y, w: s.width, h: s.height, max: false }
    };
    if let Ok(json) = serde_json::to_string(&g) {
        let _ = scriptura_library::files::write_atomic(&file(), json.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_close_while_maximized_is_remembered() {
        assert_eq!(maximized(None), Geo { x: 0, y: 0, w: 0, h: 0, max: true });
        let old = Geo { x: 10, y: 20, w: 1280, h: 820, max: false };
        assert_eq!(maximized(Some(old)), Geo { max: true, ..old });
    }

    #[test]
    fn off_screen_position_is_not_restored() {
        let mons = [(0, 0, 1920, 1080), (1920, 0, 2560, 1440)];
        let g = |x, y| Geo { x, y, w: 1280, h: 820, max: false };
        assert!(visible_on(&g(100, 100), &mons));
        assert!(visible_on(&g(3000, 200), &mons));
        // 뺀 모니터(왼쪽)에 있던 창, 화면 아래로 내려간 창
        assert!(!visible_on(&g(-2000, 100), &mons));
        assert!(!visible_on(&g(100, 1070), &mons));
    }
}
