//! 글 속 성구 표기 찾기(성구 색인). 정해진 문법만 잡고 짐작하지 않는다.
//!   요 3:16 · 요3:16 · 요한복음 3:16 · 요 3:16-18 · 요 3:16~4:2 · 요한복음 3장 16절 · 시편 23편 1-3절
//!   목록에서 이어지는 표기: "골 1:16~17; 히 1:2", "창 1:1; 6:11"(앞 책), "마 5:3, 5"(앞 장)
//! 잡지 않는 것
//!   - 책 이름 없이 홀로 적은 "(10:10)", 별칭 표에 없는 이름
//!   - 낱말 가운데의 책 이름("오전 9:30"의 "전")
//!   - 기준 장절에 없는 절, 거꾸로 된 범위
//!   - 장만 적은 것("요 3장"): 다른 숫자와 헷갈리기 쉽다

use crate::books::{find_book, Book};
use crate::reference::VerseRef;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cite {
    /// 글자 위치(char 단위, 끝은 포함하지 않음)
    pub start: usize,
    pub end: usize,
    pub from: VerseRef,
    pub to: VerseRef,
}

fn is_letter(c: char) -> bool {
    c.is_alphabetic()
}

/// (값, 다음 위치)
fn number(chars: &[char], i: usize) -> Option<(u16, usize)> {
    let mut j = i;
    while j < chars.len() && chars[j].is_ascii_digit() {
        j += 1;
    }
    if j == i || j - i > 3 {
        return None;
    }
    let n: u16 = chars[i..j].iter().collect::<String>().parse().ok()?;
    Some((n, j))
}

fn skip_spaces(chars: &[char], mut i: usize) -> usize {
    while i < chars.len() && chars[i] == ' ' {
        i += 1;
    }
    i
}

fn is_dash(c: char) -> bool {
    matches!(c, '-' | '~' | '–' | '∼' | '〜')
}

/// 장:절 꼴 하나와 범위. 반환: (장, 절, 끝 장, 끝 절, 다음 위치)
/// colon = true 면 "3:16", false 면 "3장 16절"
fn chapter_verse(chars: &[char], i: usize) -> Option<(u16, u16, u16, u16, usize)> {
    let (c, j) = number(chars, i)?;
    let j2 = skip_spaces(chars, j);
    if chars.get(j2) == Some(&':') {
        let (v, k) = number(chars, skip_spaces(chars, j2 + 1))?;
        let (c2, v2, k) = range(chars, k, c, v);
        return Some((c, v, c2, v2, k));
    }
    if matches!(chars.get(j2), Some('장' | '편')) {
        let (v, k) = number(chars, skip_spaces(chars, j2 + 1))?;
        let (c2, v2, k) = range(chars, k, c, v);
        let k2 = skip_spaces(chars, k);
        return (chars.get(k2) == Some(&'절')).then_some((c, v, c2, v2, k2 + 1));
    }
    None
}

/// 범위 꼴: -18, ~4:2. 없으면 시작과 같다.
/// 띄어 쓴 줄표 뒤 숫자에 글자가 붙거나("- 20세기") 책 이름이 이어지면("- 2 Cor") 범위가 아니다
fn range(chars: &[char], k: usize, c: u16, v: u16) -> (u16, u16, usize) {
    let d = skip_spaces(chars, k);
    if !chars.get(d).is_some_and(|&x| is_dash(x)) {
        return (c, v, k);
    }
    let s = skip_spaces(chars, d + 1);
    let Some((a, e)) = number(chars, s) else { return (c, v, k) };
    let e2 = skip_spaces(chars, e);
    if chars.get(e2) == Some(&':') {
        if let Some((b, f)) = number(chars, skip_spaces(chars, e2 + 1)) {
            return (a, b, f);
        }
        return (c, v, k);
    }
    let spaced = d > k || s > d + 1;
    if spaced && (chars.get(e).is_some_and(|&x| is_letter(x) && x != '절') || starts_numbered_book(chars, a, e)) {
        return (c, v, k);
    }
    (c, a, e)
}

/// 숫자 뒤가 숫자나 콜론으로 이어지면(예: 시각 9:30:15, 큰 수) 성구가 아니다
fn clean_end(chars: &[char], k: usize) -> bool {
    !chars.get(k).is_some_and(|c| c.is_ascii_digit() || *c == ':')
}

/// 범위를 만든다(기준 장절에 있고 거꾸로가 아닐 때만)
fn make(book: &Book, c: u16, v: u16, c2: u16, v2: u16) -> Option<(VerseRef, VerseRef)> {
    let a = VerseRef::new(book.num, c, v);
    let b = VerseRef::new(book.num, c2, v2);
    (a.in_basis() && b.in_basis() && a <= b).then_some((a, b))
}

/// 숫자 앞의 책 이름. 이름 앞이 글자이면 안 된다
fn book_before(chars: &[char], digit: usize) -> Option<(&'static Book, usize)> {
    let end = {
        let mut e = digit;
        while e > 0 && chars[e - 1] == ' ' {
            e -= 1;
        }
        e
    };
    // 이름: 글자, 숫자(요한1서), 마침표(Jn.)
    let mut s = end;
    while s > 0 && (is_letter(chars[s - 1]) || chars[s - 1] == '.' || (chars[s - 1].is_ascii_digit() && s < end && is_letter(chars[s]))) {
        s -= 1;
    }
    if s == end || !chars[s..end].iter().any(|c| is_letter(*c)) {
        return None;
    }
    // "1 John", "1  Sam" 꼴: 앞에 숫자 하나 + 띄어쓰기(여러 칸도). "3:1 John"의 1은 절 번호다
    let mut n = s;
    while n > 0 && chars[n - 1] == ' ' {
        n -= 1;
    }
    if n < s && n > 0 && matches!(chars[n - 1], '1'..='3') && (n < 2 || !is_letter(chars[n - 2]) && !chars[n - 2].is_ascii_digit() && chars[n - 2] != ':') {
        let name: String = chars[n - 1..end].iter().collect();
        if let Some(b) = find_book(&name) {
            return Some((b, n - 1));
        }
    }
    // "21요"처럼 숫자에 붙은 이름은 성구가 아니다
    if s > 0 && chars[s - 1].is_ascii_digit() {
        return None;
    }
    let name: String = chars[s..end].iter().collect();
    find_book(name.trim_end_matches('.')).map(|b| (b, s))
}

/// 숫자 v(끝 위치 e)와 뒤의 낱말이 번호 붙은 책 이름인가("2 Cor")
fn starts_numbered_book(chars: &[char], v: u16, e: usize) -> bool {
    let s = skip_spaces(chars, e);
    if !(1..=3).contains(&v) || s == e {
        return false;
    }
    let word: String = chars[s..].iter().take_while(|c| is_letter(**c) || **c == '.').collect();
    !word.is_empty() && find_book(&format!("{v}{word}")).is_some()
}

pub fn scan(text: &str) -> Vec<Cite> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() || (i > 0 && chars[i - 1].is_ascii_digit()) {
            i += 1;
            continue;
        }
        let Some((book, start)) = book_before(&chars, i) else {
            i += 1;
            continue;
        };
        let Some((c, v, c2, v2, mut k)) = chapter_verse(&chars, i).filter(|x| clean_end(&chars, x.4)) else {
            i += 1;
            continue;
        };
        let Some((a, b)) = make(book, c, v, c2, v2) else {
            i = k;
            continue;
        };
        out.push(Cite { start, end: k, from: a, to: b });
        // 이어지는 표기: "; 6:11"(같은 책), ", 5"(같은 장), ", 6:1"(같은 책)
        let mut chapter = c2;
        loop {
            let sep = skip_spaces(&chars, k);
            let Some(&p) = chars.get(sep) else { break };
            if p != ';' && p != ',' {
                break;
            }
            let n = skip_spaces(&chars, sep + 1);
            if let Some((c, v, c2, v2, e)) = chapter_verse(&chars, n).filter(|x| clean_end(&chars, x.4)) {
                match make(book, c, v, c2, v2) {
                    Some((a, b)) => out.push(Cite { start: n, end: e, from: a, to: b }),
                    None => break,
                }
                chapter = c2;
                k = e;
                continue;
            }
            // ", 5", ", 5-7" 같은 장의 절. 뒤에 글자가 바로 붙으면(", 4장") 절이 아니다
            if p != ',' {
                break;
            }
            let Some((v, e)) = number(&chars, n) else { break };
            if starts_numbered_book(&chars, v, e) {
                break;
            }
            let (c2, v2, e) = range(&chars, e, chapter, v);
            if !clean_end(&chars, e) || chars.get(e).is_some_and(|c| is_letter(*c)) {
                break;
            }
            match make(book, chapter, v, c2, v2) {
                Some((a, b)) => out.push(Cite { start: n, end: e, from: a, to: b }),
                None => break,
            }
            chapter = c2;
            k = e;
        }
        i = k.max(i + 1);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 찾은 표기를 "글자=책 장:절-장:절" 로
    fn found(text: &str) -> Vec<String> {
        let chars: Vec<char> = text.chars().collect();
        scan(text)
            .into_iter()
            .map(|c| {
                let s: String = chars[c.start..c.end].iter().collect();
                if c.from == c.to { format!("{s}={}", c.from.usfm()) } else { format!("{s}={}-{}", c.from.usfm(), c.to.usfm()) }
            })
            .collect()
    }

    #[test]
    fn 기본() {
        assert_eq!(found("요 3:16"), ["요 3:16=JHN 3:16"]);
        assert_eq!(found("(요3:16)"), ["요3:16=JHN 3:16"]);
        assert_eq!(found("요한복음 3:16에서"), ["요한복음 3:16=JHN 3:16"]);
        assert_eq!(found("요 3:16-18"), ["요 3:16-18=JHN 3:16-JHN 3:18"]);
        assert_eq!(found("요 3:16~4:2"), ["요 3:16~4:2=JHN 3:16-JHN 4:2"]);
        assert_eq!(found("요한복음 3장 16절"), ["요한복음 3장 16절=JHN 3:16"]);
        assert_eq!(found("시편 23편 1-3절"), ["시편 23편 1-3절=PSA 23:1-PSA 23:3"]);
        assert_eq!(found("요한1서 4:8"), ["요한1서 4:8=1JN 4:8"]);
        assert_eq!(found("요일 4:8"), ["요일 4:8=1JN 4:8"]);
        assert_eq!(found("1 John 4:8, John 3:16"), ["1 John 4:8=1JN 4:8", "John 3:16=JHN 3:16"]);
        // 숫자와 책 이름 사이가 여러 칸이어도 번호 붙은 책이다(요한복음이 아니다)
        assert_eq!(found("1  John 4:8"), ["1  John 4:8=1JN 4:8"]);
        assert_eq!(found("(1  Sam 1:17)"), ["1  Sam 1:17=1SA 1:17"]);
        // 앞 성구의 절 번호는 다음 책의 번호가 아니다
        assert_eq!(found("롬 3:1 John 3:16"), ["롬 3:1=ROM 3:1", "John 3:16=JHN 3:16"]);
    }

    #[test]
    fn 이어지는_표기() {
        assert_eq!(found("(골 1:16~17; 히 1:2)"), ["골 1:16~17=COL 1:16-COL 1:17", "히 1:2=HEB 1:2"]);
        assert_eq!(found("(창 1:1; 6:11)"), ["창 1:1=GEN 1:1", "6:11=GEN 6:11"]);
        assert_eq!(found("마 5:3, 5, 7-9"), ["마 5:3=MAT 5:3", "5=MAT 5:5", "7-9=MAT 5:7-MAT 5:9"]);
        assert_eq!(found("롬 5:8, 6:23"), ["롬 5:8=ROM 5:8", "6:23=ROM 6:23"]);
        // ", 4장" 은 절이 아니다
        assert_eq!(found("요 3:16, 4장에서"), ["요 3:16=JHN 3:16"]);
        // 쉼표 뒤의 숫자가 번호 붙은 책 이름의 번호이면 절이 아니다
        assert_eq!(found("롬 5:8, 2 Cor 3:1"), ["롬 5:8=ROM 5:8", "2 Cor 3:1=2CO 3:1"]);
        assert_eq!(found("마 5:3, 5 참조"), ["마 5:3=MAT 5:3", "5=MAT 5:5"]);
    }

    #[test]
    fn 줄표_뒤의_숫자() {
        // 줄표를 띄어 쓰고 숫자에 글자가 붙으면 범위가 아니다: 그 절만 잡는다
        assert_eq!(found("요 3:16 - 3가지 요점"), ["요 3:16=JHN 3:16"]);
        assert_eq!(found("롬 8:1 - 20세기 해석"), ["롬 8:1=ROM 8:1"]);
        assert_eq!(found("롬 8:1- 20세기 해석"), ["롬 8:1=ROM 8:1"]);
        assert_eq!(found("롬 3:1 - 2 Cor 3:1"), ["롬 3:1=ROM 3:1", "2 Cor 3:1=2CO 3:1"]);
        assert_eq!(found("마 5:3, 5 - 8가지"), ["마 5:3=MAT 5:3", "5=MAT 5:5"]);
        // 띄어 쓴 범위와, 붙여 쓴 범위 뒤의 조사는 그대로 된다
        assert_eq!(found("요 3:16 - 18"), ["요 3:16 - 18=JHN 3:16-JHN 3:18"]);
        assert_eq!(found("요 3:16 - 18절"), ["요 3:16 - 18=JHN 3:16-JHN 3:18"]);
        assert_eq!(found("시편 23편 1 - 3절"), ["시편 23편 1 - 3절=PSA 23:1-PSA 23:3"]);
        assert_eq!(found("요 3:16 ~ 4:2에서"), ["요 3:16 ~ 4:2=JHN 3:16-JHN 4:2"]);
        assert_eq!(found("요 3:16-18에서"), ["요 3:16-18=JHN 3:16-JHN 3:18"]);
    }

    #[test]
    fn 잡지_않는_것() {
        // 책 없이 홀로, 별칭 표에 없는 이름, 낱말 가운데의 책 이름, 시각
        assert!(found("(10:10)").is_empty());
        assert!(found("이사야서 53:5, 램 3:4").is_empty());
        assert!(found("오전 9:30에").is_empty());
        assert!(found("전 9:30:15").is_empty());
        // 기준에 없는 절, 거꾸로 된 범위, 장만
        assert!(found("요 3:99").is_empty());
        assert!(found("요 3:18-16").is_empty());
        assert!(found("요 3장, 시 23편").is_empty());
        assert!(found("21요 3:16").is_empty());
    }
}
