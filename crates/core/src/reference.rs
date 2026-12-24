//! 절 주소와 성구 해석.
//!
//! 절 ID = 책번호 × 1,000,000 + 장 × 1,000 + 절 (요 3:16 → 43003016). 0절은 표제.
//!
//! 받는 성구 형식(범위 기호는 - ~ – —):
//!   요 3:16 · 요3:16 · 요한복음 3:16 · 요 3(장) · 요 3:16-18 · 요 3:16-4:2
//!   요한복음 3장 16절 · 시편 23편 · 요 3장 16-18절
//! 책 이름은 별칭 표의 것만 받고, 장과 절은 기준 장절표(basis.rs)로 확인한다.
//! 해석 결과: 성구 / NotReference(검색어로 다룬다) / Invalid(책 이름은 맞고 장절이 틀림, 문구를 보여 준다)

use crate::basis::VERSES;
use crate::books::{book, find_book, find_code, Book, BOOKS};
use crate::lang::{lang, Lang};
use crate::tr;
use serde::Serialize;

pub fn verse_count(book_num: u8, chapter: u16) -> Option<u16> {
    let bk = book(book_num)?;
    if chapter == 0 || chapter > bk.chapters {
        return None;
    }
    let before: usize = BOOKS[..bk.num as usize - 1].iter().map(|b| b.chapters as usize).sum();
    Some(VERSES[before + chapter as usize - 1] as u16)
}

/// 중간 형식의 절 표기 "JHN 3:16" (그 자료의 장절. 0절 = 표제). 절 상한은 보지 않는다.
pub fn parse_usfm(s: &str) -> Option<VerseRef> {
    let (code, cv) = s.trim().split_once(' ')?;
    let bk = find_code(code)?;
    let (c, v) = cv.trim().split_once(':')?;
    let c: u16 = c.parse().ok()?;
    let v: u16 = v.parse().ok()?;
    if c == 0 || c > bk.chapters {
        return None;
    }
    Some(VerseRef::new(bk.num, c, v))
}

/// 중간 형식의 범위 표기 "SNG 6:13", "SNG 6:13-14", "JOL 2:28-3:2" → (시작, 끝)
pub fn parse_usfm_range(s: &str) -> Option<(VerseRef, VerseRef)> {
    let s = s.trim();
    let Some((head, tail)) = s.split_once('-') else {
        let r = parse_usfm(s)?;
        return Some((r, r));
    };
    let start = parse_usfm(head)?;
    let end = match tail.split_once(':') {
        Some((c, v)) => VerseRef::new(start.book, c.trim().parse().ok()?, v.trim().parse().ok()?),
        None => VerseRef::new(start.book, start.chapter, tail.trim().parse().ok()?),
    };
    (end >= start).then_some((start, end))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct VerseRef {
    pub book: u8,
    pub chapter: u16,
    pub verse: u16,
}

impl VerseRef {
    pub fn new(book: u8, chapter: u16, verse: u16) -> Self {
        Self { book, chapter, verse }
    }

    pub fn id(&self) -> u32 {
        self.book as u32 * 1_000_000 + self.chapter as u32 * 1_000 + self.verse as u32
    }

    pub fn from_id(id: u32) -> Option<Self> {
        let b = id / 1_000_000;
        let c = (id / 1_000) % 1_000;
        let v = id % 1_000;
        if !(1..=66).contains(&b) || c == 0 {
            return None;
        }
        Some(Self::new(b as u8, c as u16, v as u16))
    }

    /// 기준 장절에 있는 절인가(0절 표제는 아니다)
    pub fn in_basis(&self) -> bool {
        self.verse >= 1 && verse_count(self.book, self.chapter).is_some_and(|n| self.verse <= n)
    }

    pub fn cv(&self) -> String {
        format!("{}:{}", self.chapter, self.verse)
    }

    /// 중간 형식 표기: "JHN 3:16"
    pub fn usfm(&self) -> String {
        format!("{} {}", BOOKS[self.book as usize - 1].code, self.cv())
    }

    /// 한 장의 절 ID 범위(0절부터)
    pub fn chapter_span(book: u8, chapter: u16) -> (u32, u32) {
        (Self::new(book, chapter, 0).id(), Self::new(book, chapter, 999).id())
    }

    /// 같은 책의 가장 작은 절 ID. 색인 조회의 아래 끝(없으면 색인 전체를 훑는다)
    pub fn book_floor(id: u32) -> u32 {
        id - id % 1_000_000
    }

    /// 짧은 표기: "요 3:16", "John 3:16"
    pub fn label(&self) -> String {
        format!("{} {}", BOOKS[self.book as usize - 1].abbr(), self.cv())
    }
}

/// 기준 절 ID 범위의 짧은 표기: "요 3:16", "요 3:16-18", "요 3:16-4:2". 절 ID가 틀리면 빈 글
pub fn span_label(from: u32, to: u32) -> String {
    match (VerseRef::from_id(from), VerseRef::from_id(to)) {
        (Some(start), Some(end)) => Passage::Verses { start, end }.label(),
        _ => String::new(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Passage {
    Chapter { book: u8, chapter: u16 },
    /// 한 절 또는 절 범위 (start == end 이면 한 절)
    Verses { start: VerseRef, end: VerseRef },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    NotReference,
    Invalid(String),
}

impl Passage {
    pub fn book(&self) -> &'static Book {
        let num = match self {
            Passage::Chapter { book, .. } => *book,
            Passage::Verses { start, .. } => start.book,
        };
        book(num).expect("해석된 성구의 책 번호는 늘 올바르다")
    }

    /// 짧은 표기: 요 3:16-18, John 3:16-18
    pub fn label(&self) -> String {
        format!("{} {}", self.book().abbr(), self.numbers())
    }

    /// 긴 표기: 요한복음 3:16-18, 장 전체는 요한복음 3장 · 시편 23편(영어는 John 3 · Psalm 23)
    pub fn full_label(&self) -> String {
        let bk = self.book();
        match self {
            Passage::Chapter { chapter, .. } => chapter_label(bk, *chapter),
            Passage::Verses { .. } => format!("{} {}", bk.cite_name(), self.numbers()),
        }
    }

    fn numbers(&self) -> String {
        match self {
            Passage::Chapter { chapter, .. } => chapter.to_string(),
            Passage::Verses { start, end } if start == end => format!("{}:{}", start.chapter, start.verse),
            Passage::Verses { start, end } if start.chapter == end.chapter => {
                format!("{}:{}-{}", start.chapter, start.verse, end.verse)
            }
            Passage::Verses { start, end } => {
                format!("{}:{}-{}:{}", start.chapter, start.verse, end.chapter, end.verse)
            }
        }
    }
}

/// 장의 단위: 시편은 편, 나머지는 장(한국어 표기에만 쓴다)
pub fn chapter_unit(bk: &Book) -> &'static str {
    if bk.code == "PSA" {
        "편"
    } else {
        "장"
    }
}

/// 장 하나의 이름: 요한복음 3장, 시편 23편, John 3, Psalm 23
pub fn chapter_label(bk: &Book, chapter: u16) -> String {
    match lang() {
        Lang::Ko => format!("{} {}{}", bk.ko_name, chapter, chapter_unit(bk)),
        Lang::En => format!("{} {}", bk.cite_name(), chapter),
    }
}

fn format_hint() -> String {
    tr!(ko: "성구 형식을 알아보지 못했어요. 예: 요 3:16, 요 3:16-18, 요 3:16-4:2", en: "Couldn't read that reference. For example: John 3:16, John 3:16-18, John 3:16-4:2")
}

pub fn parse(input: &str) -> Result<Passage, ParseError> {
    let s = input.trim();
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    // 숫자가 시작되는 자리마다 그 앞이 책 이름인지 본다("1co 3:16"도 바르게 나뉜다)
    for (k, &(i, c)) in chars.iter().enumerate() {
        if !c.is_ascii_digit() || (k > 0 && chars[k - 1].1.is_ascii_digit()) {
            continue;
        }
        let prefix = s[..i].trim();
        if prefix.is_empty() {
            continue;
        }
        if let Some(bk) = find_book(prefix) {
            return parse_numbers(bk, &s[i..]);
        }
    }
    Err(ParseError::NotReference)
}

/// "3:16-18", "3장 16절" 같은 장절 부분을 해석한다.
fn parse_numbers(bk: &'static Book, tail: &str) -> Result<Passage, ParseError> {
    let invalid = |msg: &str| Err(ParseError::Invalid(msg.to_string()));

    // 한글 단위와 범위 기호를 :, - 로 바꾼다.
    let cs: Vec<char> = tail.chars().filter(|c| !c.is_whitespace()).collect();
    let mut t = String::new();
    for (j, &c) in cs.iter().enumerate() {
        match c {
            '-' | '~' | '–' | '—' => t.push('-'),
            '장' | '편' => {
                if cs.get(j + 1).is_some_and(|n| n.is_ascii_digit()) {
                    t.push(':');
                }
            }
            '절' => {}
            _ => t.push(c),
        }
    }
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit() || c == ':' || c == '-') {
        return invalid(&format_hint());
    }

    let parts: Vec<&str> = t.split('-').collect();
    if parts.len() > 2 {
        return invalid(&format_hint());
    }
    let Some((c1, v1)) = chapter_verse(parts[0]) else {
        return invalid(&format_hint());
    };
    check_chapter(bk, c1)?;

    if parts.len() == 1 {
        return match v1 {
            None => Ok(Passage::Chapter { book: bk.num, chapter: c1 }),
            Some(v) => {
                check_verse(bk, c1, v)?;
                let r = VerseRef::new(bk.num, c1, v);
                Ok(Passage::Verses { start: r, end: r })
            }
        };
    }

    let Some(v1) = v1 else {
        return invalid(&tr!(
            ko: "장 범위(예: 요 3-4)는 아직 받지 않아요. 절까지 써 주세요. 예: 요 3:1-4:54",
            en: "Chapter ranges (like John 3-4) aren't supported yet. Include verses, for example John 3:1-4:54"
        ));
    };
    check_verse(bk, c1, v1)?;
    let (c2, v2) = if parts[1].contains(':') {
        match chapter_verse(parts[1]) {
            Some((c, Some(v))) => (c, v),
            _ => return invalid(&format_hint()),
        }
    } else {
        match parts[1].parse::<u16>() {
            Ok(v) => (c1, v),
            Err(_) => return invalid(&format_hint()),
        }
    };
    check_chapter(bk, c2)?;
    check_verse(bk, c2, v2)?;
    let start = VerseRef::new(bk.num, c1, v1);
    let end = VerseRef::new(bk.num, c2, v2);
    if end < start {
        return invalid(&tr!(ko: "범위의 끝이 시작보다 앞이에요.", en: "The end of the range comes before the start."));
    }
    Ok(Passage::Verses { start, end })
}

/// "3" → (3, None), "3:16" → (3, Some(16))
fn chapter_verse(s: &str) -> Option<(u16, Option<u16>)> {
    match s.split_once(':') {
        None => Some((s.parse().ok()?, None)),
        Some((c, v)) => {
            if v.contains(':') {
                return None;
            }
            Some((c.parse().ok()?, Some(v.parse().ok()?)))
        }
    }
}

fn check_chapter(bk: &Book, c: u16) -> Result<(), ParseError> {
    if c >= 1 && c <= bk.chapters {
        return Ok(());
    }
    let unit = chapter_unit(bk);
    let (name, abbr, n) = (bk.name(), bk.abbr(), bk.chapters);
    let msg = match (lang(), bk.chapters) {
        (Lang::Ko, 1) => format!("{name}{} 1{unit}뿐이에요. 절이라면 {abbr} 1:{c}처럼 써 주세요.", topic(name)),
        (Lang::Ko, _) => format!("{name}{} {n}{unit}까지 있어요.", topic(name)),
        (Lang::En, 1) => format!("{name} has only one chapter. For a verse, write {abbr} 1:{c}."),
        (Lang::En, _) => format!("{name} has {n} chapters."),
    };
    Err(ParseError::Invalid(msg))
}

fn check_verse(bk: &Book, c: u16, v: u16) -> Result<(), ParseError> {
    if v == 0 {
        return Err(ParseError::Invalid(tr!(ko: "절 번호는 1부터예요.", en: "Verse numbers start at 1.")));
    }
    match verse_count(bk.num, c) {
        Some(n) if v > n => {
            let unit = chapter_unit(bk);
            let (name, topic) = (bk.name(), topic(unit));
            let chapter = chapter_label(bk, c);
            Err(ParseError::Invalid(tr!(ko: "{name} {c}{unit}{topic} {n}절까지 있어요.", en: "{chapter} has {n} verses.")))
        }
        _ => Ok(()),
    }
}

fn topic(word: &str) -> &'static str {
    match word.chars().last() {
        Some(c) if ('가'..='힣').contains(&c) && !(c as u32 - '가' as u32).is_multiple_of(28) => "은",
        _ => "는",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verses(b: u8, c1: u16, v1: u16, c2: u16, v2: u16) -> Passage {
        Passage::Verses { start: VerseRef::new(b, c1, v1), end: VerseRef::new(b, c2, v2) }
    }

    fn ok(s: &str) -> Passage {
        parse(s).unwrap_or_else(|e| panic!("{s}: {e:?}"))
    }

    fn invalid(s: &str) -> String {
        match parse(s) {
            Err(ParseError::Invalid(m)) => m,
            other => panic!("{s}: Invalid 를 기대했지만 {other:?}"),
        }
    }

    #[test]
    fn 절_id() {
        let r = VerseRef::new(43, 3, 16);
        assert_eq!(r.id(), 43003016);
        assert_eq!(VerseRef::from_id(43003016), Some(r));
        assert_eq!(VerseRef::from_id(1001001), Some(VerseRef::new(1, 1, 1)));
        assert_eq!(VerseRef::from_id(19051000), Some(VerseRef::new(19, 51, 0)));
        assert_eq!(VerseRef::from_id(67001001), None);
        assert_eq!(VerseRef::from_id(43000016), None);
    }

    #[test]
    fn 한_절() {
        for s in ["요 3:16", "요3:16", "요한복음 3:16", "  요 3 : 16 ", "JHN 3:16", "John 3:16", "요한복음 3장 16절", "요 3장16절"] {
            assert_eq!(ok(s), verses(43, 3, 16, 3, 16), "{s}");
        }
    }

    #[test]
    fn 장_전체() {
        assert_eq!(ok("요 3"), Passage::Chapter { book: 43, chapter: 3 });
        assert_eq!(ok("요한복음 3장"), Passage::Chapter { book: 43, chapter: 3 });
        assert_eq!(ok("시편 23편"), Passage::Chapter { book: 19, chapter: 23 });
        assert_eq!(ok("시 119"), Passage::Chapter { book: 19, chapter: 119 });
    }

    #[test]
    fn 범위() {
        assert_eq!(ok("요 3:16-18"), verses(43, 3, 16, 3, 18));
        assert_eq!(ok("요 3:16~18"), verses(43, 3, 16, 3, 18));
        assert_eq!(ok("요 3장 16-18절"), verses(43, 3, 16, 3, 18));
        assert_eq!(ok("요 3:16-4:2"), verses(43, 3, 16, 4, 2));
        assert_eq!(ok("요 3장 16절 - 4장 2절"), verses(43, 3, 16, 4, 2));
        assert_eq!(ok("창1:1-3"), verses(1, 1, 1, 1, 3));
    }

    #[test]
    fn 숫자가_든_책_이름() {
        assert_eq!(ok("1co 13:4"), verses(46, 13, 4, 13, 4));
        assert_eq!(ok("1 Corinthians 13:4"), verses(46, 13, 4, 13, 4));
        assert_eq!(ok("고전 13:4"), verses(46, 13, 4, 13, 4));
        assert_eq!(ok("요한1서 4:8"), verses(62, 4, 8, 4, 8));
        assert_eq!(ok("요일 4:8"), verses(62, 4, 8, 4, 8));
        assert_eq!(ok("3JN 1:4"), verses(64, 1, 4, 1, 4));
    }

    #[test]
    fn 성구가_아니면_검색어() {
        for s in ["", "사랑", "생명의 떡", "요한 3:16", "3:16", "사랑 1", "Joh 3:16", "떡 5개"] {
            assert_eq!(parse(s), Err(ParseError::NotReference), "{s}");
        }
    }

    #[test]
    fn 장절이_틀리면_알려_준다() {
        assert_eq!(invalid("창 51"), "창세기는 50장까지 있어요.");
        assert_eq!(invalid("시 151"), "시편은 150편까지 있어요.");
        assert_eq!(invalid("유 5"), "유다서는 1장뿐이에요. 절이라면 유 1:5처럼 써 주세요.");
        assert_eq!(invalid("요 3:0"), "절 번호는 1부터예요.");
        assert_eq!(invalid("요 3:18-16"), "범위의 끝이 시작보다 앞이에요.");
        assert!(invalid("요 3-4").starts_with("장 범위"));
        assert_eq!(invalid("요 3:16:2"), format_hint());
        assert_eq!(invalid("요 3번"), format_hint());
        assert_eq!(invalid("요 99999"), format_hint());
        assert_eq!(invalid("요 3:16-4:2-5"), format_hint());
    }

    #[test]
    fn 절_번호_상한() {
        assert_eq!(invalid("요 3:37"), "요한복음 3장은 36절까지 있어요.");
        assert_eq!(invalid("시 23:7"), "시편 23편은 6절까지 있어요.");
        assert_eq!(invalid("요 3:16-40"), "요한복음 3장은 36절까지 있어요.");
        assert_eq!(ok("요 3:36"), verses(43, 3, 36, 3, 36));
    }

    #[test]
    fn 기준_장절표() {
        // 표가 책·장 순서와 어긋나면 이 값들이 틀어진다
        let total: usize = BOOKS.iter().map(|b| b.chapters as usize).sum();
        assert_eq!(total, VERSES.len());
        assert_eq!(verse_count(1, 1), Some(31));
        assert_eq!(verse_count(19, 119), Some(176));
        assert_eq!(verse_count(39, 4), Some(6)); // 말라기 4장(개역)
        assert_eq!(verse_count(40, 1), Some(25));
        assert_eq!(verse_count(22, 6), Some(14)); // 아가 6장: 개역 14절, KJV 13절
        assert_eq!(verse_count(64, 1), Some(15)); // 요삼: 개역 15절, KJV 14절
        assert_eq!(verse_count(66, 22), Some(21));
        assert_eq!(verse_count(66, 23), None);
        assert_eq!(verse_count(67, 1), None);
    }

    #[test]
    fn 중간_형식_성구() {
        assert_eq!(parse_usfm("JHN 3:16"), Some(VerseRef::new(43, 3, 16)));
        assert_eq!(parse_usfm("psa 3:0"), Some(VerseRef::new(19, 3, 0)));
        assert_eq!(parse_usfm("JHN 22:1"), None);
        assert_eq!(parse_usfm("요 3:16"), None);
        assert_eq!(parse_usfm("JHN 3"), None);
        let r = |b, c, v| VerseRef::new(b, c, v);
        assert_eq!(parse_usfm_range("SNG 6:13-14"), Some((r(22, 6, 13), r(22, 6, 14))));
        assert_eq!(parse_usfm_range("JOL 2:28-3:2"), Some((r(29, 2, 28), r(29, 3, 2))));
        assert_eq!(parse_usfm_range("1SA 30:30"), Some((r(9, 30, 30), r(9, 30, 30))));
        assert_eq!(parse_usfm_range("SNG 6:14-13"), None);
    }

    #[test]
    fn 표기() {
        assert_eq!(ok("요한복음 3:16").label(), "요 3:16");
        assert_eq!(ok("요 3:16-18").label(), "요 3:16-18");
        assert_eq!(ok("요 3:16-4:2").full_label(), "요한복음 3:16-4:2");
        assert_eq!(ok("요 3").full_label(), "요한복음 3장");
        assert_eq!(ok("시 23").full_label(), "시편 23편");
    }

    #[test]
    fn 영어_표기와_안내() {
        crate::lang::set_lang(Lang::En);
        assert_eq!(ok("요 3:16").label(), "John 3:16");
        assert_eq!(ok("1co 13:4-7").label(), "1 Cor 13:4-7");
        assert_eq!(ok("John 3").full_label(), "John 3");
        assert_eq!(ok("시 23").full_label(), "Psalm 23");
        assert_eq!(ok("Ps 23:1").full_label(), "Psalm 23:1");
        let msg = |s: &str| match parse(s) {
            Err(ParseError::Invalid(m)) => m,
            other => panic!("{s}: {other:?}"),
        };
        assert_eq!(msg("John 22:1"), "John has 21 chapters.");
        assert_eq!(msg("John 3:99"), "John 3 has 36 verses.");
        assert_eq!(msg("Jude 3"), "Jude has only one chapter. For a verse, write Jude 1:3.");
        assert_eq!(msg("John 3:0"), "Verse numbers start at 1.");
        crate::lang::set_lang(Lang::Ko);
        assert_eq!(msg("요 22:1"), "요한복음은 21장까지 있어요.");
    }
}
