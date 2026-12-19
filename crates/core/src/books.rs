//! 66권 표와 책 이름 별칭 표.
//!
//! 책 이름은 이 표의 별칭만 받는다(비슷한 이름을 짐작하지 않는다). 장 수는 기준 장절(한국어 역본, KJV 전통).

use crate::lang::{lang, Lang};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct Book {
    pub num: u8,
    /// USFM 3글자 코드
    pub code: &'static str,
    pub ko_abbr: &'static str,
    pub ko_name: &'static str,
    pub en_name: &'static str,
    /// SBL 약어
    pub en_abbr: &'static str,
    /// 기준 장절의 장 수
    pub chapters: u16,
    /// 그 밖의 별칭
    #[serde(skip)]
    pub extra: &'static [&'static str],
}

impl Book {
    /// 지금 언어의 책 이름: 요한복음, John
    pub fn name(&self) -> &'static str {
        match lang() {
            Lang::Ko => self.ko_name,
            Lang::En => self.en_name,
        }
    }

    /// 성구 표기에 쓰는 책 이름: 시편 23:1, Psalm 23:1(영어는 시편만 홀수꼴)
    pub fn cite_name(&self) -> &'static str {
        match lang() {
            Lang::En if self.code == "PSA" => "Psalm",
            _ => self.name(),
        }
    }

    /// 지금 언어의 짧은 이름: 요, John, 1 Cor(SBL 약어, 앞 숫자 뒤는 띄운다)
    pub fn abbr(&self) -> String {
        match lang() {
            Lang::Ko => self.ko_abbr.to_string(),
            Lang::En => match self.en_abbr.split_at_checked(1) {
                Some((d, rest)) if d.chars().all(|c| c.is_ascii_digit()) => format!("{d} {rest}"),
                _ => self.en_abbr.to_string(),
            },
        }
    }
}

// 책 표의 한 줄(열 이름이 곧 인자 이름이라 묶지 않는다)
#[allow(clippy::too_many_arguments)]
const fn b(
    num: u8,
    code: &'static str,
    ko_abbr: &'static str,
    ko_name: &'static str,
    en_name: &'static str,
    en_abbr: &'static str,
    chapters: u16,
    extra: &'static [&'static str],
) -> Book {
    Book { num, code, ko_abbr, ko_name, en_name, en_abbr, chapters, extra }
}

pub const BOOKS: [Book; 66] = [
    b(1, "GEN", "창", "창세기", "Genesis", "Gen", 50, &[]),
    b(2, "EXO", "출", "출애굽기", "Exodus", "Exod", 40, &[]),
    b(3, "LEV", "레", "레위기", "Leviticus", "Lev", 27, &[]),
    b(4, "NUM", "민", "민수기", "Numbers", "Num", 36, &[]),
    b(5, "DEU", "신", "신명기", "Deuteronomy", "Deut", 34, &[]),
    b(6, "JOS", "수", "여호수아", "Joshua", "Josh", 24, &[]),
    b(7, "JDG", "삿", "사사기", "Judges", "Judg", 21, &[]),
    b(8, "RUT", "룻", "룻기", "Ruth", "Ruth", 4, &[]),
    b(9, "1SA", "삼상", "사무엘상", "1 Samuel", "1Sam", 31, &[]),
    b(10, "2SA", "삼하", "사무엘하", "2 Samuel", "2Sam", 24, &[]),
    b(11, "1KI", "왕상", "열왕기상", "1 Kings", "1Kgs", 22, &[]),
    b(12, "2KI", "왕하", "열왕기하", "2 Kings", "2Kgs", 25, &[]),
    b(13, "1CH", "대상", "역대상", "1 Chronicles", "1Chr", 29, &[]),
    b(14, "2CH", "대하", "역대하", "2 Chronicles", "2Chr", 36, &[]),
    b(15, "EZR", "스", "에스라", "Ezra", "Ezra", 10, &[]),
    b(16, "NEH", "느", "느헤미야", "Nehemiah", "Neh", 13, &[]),
    b(17, "EST", "에", "에스더", "Esther", "Esth", 10, &[]),
    b(18, "JOB", "욥", "욥기", "Job", "Job", 42, &[]),
    b(19, "PSA", "시", "시편", "Psalms", "Ps", 150, &["Psalm"]),
    b(20, "PRO", "잠", "잠언", "Proverbs", "Prov", 31, &[]),
    b(21, "ECC", "전", "전도서", "Ecclesiastes", "Eccl", 12, &[]),
    b(22, "SNG", "아", "아가", "Song of Songs", "Song", 8, &["Song of Solomon"]),
    b(23, "ISA", "사", "이사야", "Isaiah", "Isa", 66, &[]),
    b(24, "JER", "렘", "예레미야", "Jeremiah", "Jer", 52, &[]),
    b(25, "LAM", "애", "예레미야애가", "Lamentations", "Lam", 5, &["애가"]),
    b(26, "EZK", "겔", "에스겔", "Ezekiel", "Ezek", 48, &[]),
    b(27, "DAN", "단", "다니엘", "Daniel", "Dan", 12, &[]),
    b(28, "HOS", "호", "호세아", "Hosea", "Hos", 14, &[]),
    b(29, "JOL", "욜", "요엘", "Joel", "Joel", 3, &[]),
    b(30, "AMO", "암", "아모스", "Amos", "Amos", 9, &[]),
    b(31, "OBA", "옵", "오바댜", "Obadiah", "Obad", 1, &[]),
    b(32, "JON", "욘", "요나", "Jonah", "Jonah", 4, &[]),
    b(33, "MIC", "미", "미가", "Micah", "Mic", 7, &[]),
    b(34, "NAM", "나", "나훔", "Nahum", "Nah", 3, &[]),
    b(35, "HAB", "합", "하박국", "Habakkuk", "Hab", 3, &[]),
    b(36, "ZEP", "습", "스바냐", "Zephaniah", "Zeph", 3, &[]),
    b(37, "HAG", "학", "학개", "Haggai", "Hag", 2, &[]),
    b(38, "ZEC", "슥", "스가랴", "Zechariah", "Zech", 14, &[]),
    b(39, "MAL", "말", "말라기", "Malachi", "Mal", 4, &[]),
    b(40, "MAT", "마", "마태복음", "Matthew", "Matt", 28, &[]),
    b(41, "MRK", "막", "마가복음", "Mark", "Mark", 16, &[]),
    b(42, "LUK", "눅", "누가복음", "Luke", "Luke", 24, &[]),
    b(43, "JHN", "요", "요한복음", "John", "John", 21, &[]),
    b(44, "ACT", "행", "사도행전", "Acts", "Acts", 28, &[]),
    b(45, "ROM", "롬", "로마서", "Romans", "Rom", 16, &[]),
    b(46, "1CO", "고전", "고린도전서", "1 Corinthians", "1Cor", 16, &[]),
    b(47, "2CO", "고후", "고린도후서", "2 Corinthians", "2Cor", 13, &[]),
    b(48, "GAL", "갈", "갈라디아서", "Galatians", "Gal", 6, &[]),
    b(49, "EPH", "엡", "에베소서", "Ephesians", "Eph", 6, &[]),
    b(50, "PHP", "빌", "빌립보서", "Philippians", "Phil", 4, &[]),
    b(51, "COL", "골", "골로새서", "Colossians", "Col", 4, &[]),
    b(52, "1TH", "살전", "데살로니가전서", "1 Thessalonians", "1Thess", 5, &[]),
    b(53, "2TH", "살후", "데살로니가후서", "2 Thessalonians", "2Thess", 3, &[]),
    b(54, "1TI", "딤전", "디모데전서", "1 Timothy", "1Tim", 6, &[]),
    b(55, "2TI", "딤후", "디모데후서", "2 Timothy", "2Tim", 4, &[]),
    b(56, "TIT", "딛", "디도서", "Titus", "Titus", 3, &[]),
    b(57, "PHM", "몬", "빌레몬서", "Philemon", "Phlm", 1, &[]),
    b(58, "HEB", "히", "히브리서", "Hebrews", "Heb", 13, &[]),
    b(59, "JAS", "약", "야고보서", "James", "Jas", 5, &[]),
    b(60, "1PE", "벧전", "베드로전서", "1 Peter", "1Pet", 5, &[]),
    b(61, "2PE", "벧후", "베드로후서", "2 Peter", "2Pet", 3, &[]),
    b(62, "1JN", "요일", "요한일서", "1 John", "1John", 5, &["요한1서"]),
    b(63, "2JN", "요이", "요한이서", "2 John", "2John", 1, &["요한2서"]),
    b(64, "3JN", "요삼", "요한삼서", "3 John", "3John", 1, &["요한3서"]),
    b(65, "JUD", "유", "유다서", "Jude", "Jude", 1, &[]),
    b(66, "REV", "계", "요한계시록", "Revelation", "Rev", 22, &["계시록"]),
];

pub fn normalize_alias(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace() && *c != '.')
        .flat_map(char::to_lowercase)
        .collect()
}

/// 별칭 표를 만든다. 서로 다른 두 책이 같은 별칭을 가지면 오류.
pub fn build_aliases() -> Result<HashMap<String, u8>, String> {
    let mut map: HashMap<String, u8> = HashMap::new();
    for bk in BOOKS.iter() {
        let names = [bk.code, bk.ko_abbr, bk.ko_name, bk.en_name, bk.en_abbr]
            .into_iter()
            .chain(bk.extra.iter().copied());
        for name in names {
            let key = normalize_alias(name);
            if key.is_empty() {
                return Err(format!("{} 의 별칭이 비어 있음", bk.code));
            }
            match map.get(&key) {
                Some(&other) if other != bk.num => {
                    return Err(format!(
                        "별칭 '{}' 이 {} 와 {} 에 겹침",
                        name,
                        BOOKS[other as usize - 1].code,
                        bk.code
                    ));
                }
                _ => {
                    map.insert(key, bk.num);
                }
            }
        }
    }
    Ok(map)
}

fn aliases() -> &'static HashMap<String, u8> {
    static ALIASES: OnceLock<HashMap<String, u8>> = OnceLock::new();
    ALIASES.get_or_init(|| build_aliases().expect("책 별칭 표가 겹친다"))
}

pub fn book(num: u8) -> Option<&'static Book> {
    if (1..=66).contains(&num) {
        Some(&BOOKS[num as usize - 1])
    } else {
        None
    }
}

/// USFM 코드로 찾는다(대소문자 무시)
pub fn find_code(code: &str) -> Option<&'static Book> {
    BOOKS.iter().find(|b| b.code.eq_ignore_ascii_case(code))
}

pub fn find_book(name: &str) -> Option<&'static Book> {
    aliases().get(&normalize_alias(name)).and_then(|&n| book(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 별칭이_겹치지_않는다() {
        build_aliases().unwrap();
    }

    #[test]
    fn 번호가_차례대로다() {
        for (i, bk) in BOOKS.iter().enumerate() {
            assert_eq!(bk.num as usize, i + 1, "{}", bk.code);
        }
    }

    #[test]
    fn 장_수_합계는_1189() {
        let total: u32 = BOOKS.iter().map(|b| b.chapters as u32).sum();
        assert_eq!(total, 1189);
    }

    #[test]
    fn 여러_이름으로_찾는다() {
        for name in ["요", "요한복음", "JHN", "jhn", "John", "john"] {
            assert_eq!(find_book(name).unwrap().code, "JHN", "{name}");
        }
        assert_eq!(find_book("1 John").unwrap().code, "1JN");
        assert_eq!(find_book("1john").unwrap().code, "1JN");
        assert_eq!(find_book("요일").unwrap().code, "1JN");
        assert_eq!(find_book("Song of Solomon").unwrap().code, "SNG");
        assert_eq!(find_book("시편").unwrap().code, "PSA");
    }

    #[test]
    fn 표에_없는_이름은_짐작하지_않는다() {
        for name in ["요한", "요한복", "창세", "Joh", "", "사랑"] {
            assert!(find_book(name).is_none(), "{name}");
        }
    }
}
