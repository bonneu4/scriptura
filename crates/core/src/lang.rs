//! 화면 언어. 앱이 만드는 글(오류, 안내, 성구 표기, 품사 풀이 …)을 이 언어로 만든다. `set_lang` 전에는 한국어(명령줄 도구는 늘 한국어).
//! 글은 쓰는 자리에 적는다: `tr!(ko: "…{x}…", en: "…{x}…")`. 언어를 더하면 `Lang`, `tr!`, `pick`에 팔을 더한다.
//! 기록(logs)의 글과 자료 안의 값(자료 종류, 폴더 이름)은 옮기지 않는다.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Ko,
    En,
}

impl Lang {
    pub fn from_code(code: &str) -> Option<Lang> {
        match code {
            "ko" => Some(Lang::Ko),
            "en" => Some(Lang::En),
            _ => None,
        }
    }
}

// 코어의 테스트에서는 줄기(스레드)마다 따로 둔다: 영어를 보는 테스트가 다른 테스트의 한국어를 바꾸지 않게
#[cfg(not(test))]
static LANG: AtomicU8 = AtomicU8::new(0);
#[cfg(test)]
thread_local! {
    static LANG: AtomicU8 = const { AtomicU8::new(0) };
}

fn load() -> u8 {
    #[cfg(not(test))]
    return LANG.load(Ordering::Relaxed);
    #[cfg(test)]
    return LANG.with(|l| l.load(Ordering::Relaxed));
}

fn store(v: u8) {
    #[cfg(not(test))]
    LANG.store(v, Ordering::Relaxed);
    #[cfg(test)]
    LANG.with(|l| l.store(v, Ordering::Relaxed));
}

pub fn lang() -> Lang {
    match load() {
        1 => Lang::En,
        _ => Lang::Ko,
    }
}

pub fn set_lang(l: Lang) {
    store(match l {
        Lang::Ko => 0,
        Lang::En => 1,
    });
}

pub fn pick<T>(ko: T, en: T) -> T {
    match lang() {
        Lang::Ko => ko,
        Lang::En => en,
    }
}

/// 지금 언어의 글(String). 글 안의 `{x}`는 그 자리의 변수다: `tr!(ko: "{n}개", en: "{n} items")`
#[macro_export]
macro_rules! tr {
    (ko: $ko:literal, en: $en:literal $(,)?) => {
        match $crate::lang::lang() {
            $crate::lang::Lang::Ko => format!($ko),
            $crate::lang::Lang::En => format!($en),
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 언어마다_글() {
        let n = 3;
        assert_eq!(tr!(ko: "{n}개", en: "{n} items"), "3개");
        set_lang(Lang::En);
        assert_eq!(tr!(ko: "{n}개", en: "{n} items"), "3 items");
        assert_eq!(pick("가", "a"), "a");
        set_lang(Lang::Ko);
        assert_eq!(Lang::from_code("en"), Some(Lang::En));
        assert_eq!(Lang::from_code("fr"), None);
    }
}
