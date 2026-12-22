//! 화면(src/state.ts)도 똑같이 하는 규칙들: 성구 표기, 장 이름. 같은 사례(shared.json)로 양쪽을 본다.
//! 화면 쪽은 src/state.test.ts, Strong 번호는 crates/library/src/text.rs.

#![allow(clippy::unwrap_used)]

use scriptura_core::reference::chapter_label;
use scriptura_core::{book, parse, set_lang, span_label, verse_count, Book, Lang, Passage, VerseRef, BOOKS};
use serde_json::Value;

fn num(v: &Value) -> u32 {
    u32::try_from(v.as_u64().unwrap()).unwrap()
}

fn book_of(v: &Value) -> &'static Book {
    book(u8::try_from(num(v)).unwrap()).unwrap()
}

/// 화면 언어는 프로그램에 하나라서 한 시험에서 차례로 본다
#[test]
fn labels_in_both_languages() {
    for (lang, key) in [(Lang::Ko, "ko"), (Lang::En, "en")] {
        set_lang(lang);
        labels_match_the_shared_cases(key);
        every_label_reads_back();
    }
}

/// 모든 장과 절: 앱이 적은 표기를 앱이 같은 곳으로 읽는다
fn every_label_reads_back() {
    for b in &BOOKS {
        for c in 1..=b.chapters {
            let label = chapter_label(b, c);
            assert_eq!(parse(&label), Ok(Passage::Chapter { book: b.num, chapter: c }), "{label}");
            for v in 1..=verse_count(b.num, c).unwrap() {
                let r = VerseRef::new(b.num, c, v);
                let passage = Passage::Verses { start: r, end: r };
                for label in [r.label(), passage.full_label()] {
                    assert_eq!(parse(&label).as_ref(), Ok(&passage), "{label}");
                }
            }
        }
    }
}

fn labels_match_the_shared_cases(key: &str) {
    let cases: Value = serde_json::from_str(include_str!("shared.json")).unwrap();
    let list = |k: &str| cases[k].as_array().unwrap().clone();
    for b in list("books") {
        assert_eq!(serde_json::to_value(book_of(&b["num"])).unwrap(), b);
    }
    for s in list("spans") {
        assert_eq!(span_label(num(&s["from"]), num(&s["to"])), s[key].as_str().unwrap());
    }
    for c in list("chapters") {
        let chapter = u16::try_from(num(&c["chapter"])).unwrap();
        assert_eq!(chapter_label(book_of(&c["book"]), chapter), c[key].as_str().unwrap());
    }
}
