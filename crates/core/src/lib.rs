//! Scriptura 코어: 66권 표, 기준 장절, 성구, 검색어, 품사 코드, 화면 언어.

pub mod basis;
pub mod books;
pub mod cite;
pub mod lang;
pub mod morph;
pub mod query;
pub mod reference;

pub use lang::{lang, pick, set_lang, Lang};
pub use books::{book, find_book, find_code, Book, BOOKS};
pub use query::{describe, describe_unit, parse_query, Query, Term, Unit};
pub use reference::{chapter_label, parse, parse_usfm, parse_usfm_range, span_label, verse_count, ParseError, Passage, VerseRef};
