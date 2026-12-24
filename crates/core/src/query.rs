//! 검색어 해석.
//!
//!   떡           어절이 '떡'으로 시작 (기본)
//!   *떡          어절 안 어디든
//!   =떡          어절이 정확히 '떡'
//!   떡 물고기     모두 들어 있는 절
//!   "생명의 떡"   띄어쓰기까지 그대로 이어진 곳
//!   떡|빵        하나라도 들어 있으면 (| 앞뒤에 띄어쓰기를 해도 된다)
//!   -보리        이것이 들어 있는 절은 뺀다 (-"보리 떡" 처럼 구도 뺄 수 있다)
//!
//! 검색 실행은 scriptura-library. 여기서는 입력을 나누고 설명 한 줄을 만든다.

use crate::lang::{lang, pick, Lang};
use crate::tr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Term {
    Prefix(String),
    Contains(String),
    Exact(String),
    Phrase(String),
}

impl Term {
    pub fn text(&self) -> &str {
        match self {
            Term::Prefix(t) | Term::Contains(t) | Term::Exact(t) | Term::Phrase(t) => t,
        }
    }
}

/// 검색어 전체: groups 는 모두 맞아야 하고(그리고), 한 묶음 안의 낱말은 하나만 맞으면 된다(또는).
/// not 에 든 것이 하나라도 있는 절은 뺀다.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    pub groups: Vec<Vec<Term>>,
    pub not: Vec<Term>,
}

impl Query {
    /// 찾은 곳 표시에 쓸 낱말들(뺄 낱말은 넣지 않는다)
    pub fn terms(&self) -> Vec<Term> {
        self.groups.iter().flatten().cloned().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }
}

/// 입력을 낱말 조각으로 나눈다: (빼기, 낱말) 또는 "|"
enum Piece {
    Word(bool, Term),
    Or,
}

fn pieces(q: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut rest = q;
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }
        if let Some(r) = rest.strip_prefix('|') {
            out.push(Piece::Or);
            rest = r;
            continue;
        }
        // 앞의 - 는 빼기. "-" 하나만 있으면 낱말로 본다
        let (neg, body) = match rest.strip_prefix('-') {
            Some(r) if !r.is_empty() && !r.starts_with(char::is_whitespace) && !r.starts_with('|') => (true, r),
            _ => (false, rest),
        };
        if let Some(after) = body.strip_prefix('"') {
            // 닫는 따옴표가 없으면 끝까지를 구로 본다
            let (inner, next) = after.split_once('"').unwrap_or((after, ""));
            let text = inner.split_whitespace().collect::<Vec<_>>().join(" ");
            if !text.is_empty() {
                out.push(Piece::Word(neg, Term::Phrase(text)));
            }
            rest = next;
            continue;
        }
        let end = body.find(|c: char| c.is_whitespace() || c == '|').unwrap_or(body.len());
        let word = &body[..end];
        rest = &body[end..];
        let term = match (word.strip_prefix('*'), word.strip_prefix('=')) {
            (Some(t), _) if !t.is_empty() => Term::Contains(t.to_string()),
            (_, Some(t)) if !t.is_empty() => Term::Exact(t.to_string()),
            _ => Term::Prefix(word.to_string()),
        };
        out.push(Piece::Word(neg, term));
    }
    out
}

pub fn parse_query(q: &str) -> Query {
    let mut query = Query::default();
    // 앞이 낱말 + | 이면 앞 묶음에 붙인다. 뺄 낱말 뒤의 | 는 무시한다
    let mut join = false;
    let mut last_pos = false;
    for p in pieces(q) {
        match p {
            Piece::Or => join = last_pos,
            Piece::Word(true, t) => {
                query.not.push(t);
                join = false;
                last_pos = false;
            }
            Piece::Word(false, t) => {
                match query.groups.last_mut() {
                    Some(g) if join => g.push(t),
                    _ => query.groups.push(vec![t]),
                }
                join = false;
                last_pos = true;
            }
        }
    }
    query
}

fn one(t: &Term) -> String {
    match (lang(), t) {
        (Lang::Ko, Term::Prefix(s)) => format!("'{s}'{} 시작하는 낱말", ro(s)),
        (Lang::Ko, Term::Contains(s)) => format!("'{s}'{} 들어 있는 낱말", iga(s)),
        (Lang::Ko, Term::Exact(s)) => format!("정확히 '{s}'인 낱말"),
        (Lang::Ko, Term::Phrase(s)) => format!("\"{s}\"{} 그대로 이어진 곳", iga(s)),
        (Lang::En, Term::Prefix(s)) => format!("words starting with '{s}'"),
        (Lang::En, Term::Contains(s)) => format!("words containing '{s}'"),
        (Lang::En, Term::Exact(s)) => format!("exactly '{s}'"),
        (Lang::En, Term::Phrase(s)) => format!("the phrase \"{s}\""),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Verse,
    /// 주석·사전 같은 자료의 글
    Text,
}

/// "'떡'으로 시작하는 낱말 + '물고기'로 시작하는 낱말이 모두 들어 있는 절"
pub fn describe(q: &Query) -> String {
    describe_unit(q, Unit::Verse)
}

pub fn describe_unit(q: &Query, unit: Unit) -> String {
    let unit = match (lang(), unit) {
        (Lang::Ko, Unit::Verse) => "절",
        (Lang::Ko, Unit::Text) => "글",
        (Lang::En, Unit::Verse) => "Verses",
        (Lang::En, Unit::Text) => "Entries",
    };
    let or = pick(" 또는 ", " or ");
    let group = |g: &Vec<Term>, wrap: bool| {
        let s = g.iter().map(one).collect::<Vec<_>>().join(or);
        if wrap && g.len() > 1 {
            format!("({s})")
        } else {
            s
        }
    };
    let base = match q.groups.as_slice() {
        [] => String::new(),
        [g] if g.len() == 1 => one(&g[0]),
        [g] => {
            let g = group(g, false);
            tr!(ko: "{g}이 하나라도 들어 있는 {unit}", en: "{unit} with any of: {g}")
        }
        gs => {
            let all = gs.iter().map(|g| group(g, true)).collect::<Vec<_>>().join(" + ");
            tr!(ko: "{all}이 모두 들어 있는 {unit}", en: "{unit} with all of: {all}")
        }
    };
    if !q.not.is_empty() {
        let not = q.not.iter().map(one).collect::<Vec<_>>().join(", ");
        if base.is_empty() {
            return tr!(ko: "뺄 낱말만 있어요(빼기: {not}). 찾을 낱말을 함께 넣어 주세요.", en: "There are only words to leave out (leaving out: {not}). Add a word to find.");
        }
        return tr!(ko: "{base} · 빼기: {not}", en: "{base} · leaving out: {not}");
    }
    base
}

/// 마지막 글자의 받침 번호(0 = 받침 없음). 끝의 문장부호는 건너뛴다('떡.'이).
/// 그 글자가 한글이 아니면(숫자, 로마자) 읽는 법을 짐작해야 하므로 None.
fn jong(s: &str) -> Option<u32> {
    let c = s.chars().rev().find(|c| c.is_alphanumeric())?;
    ('가'..='힣').contains(&c).then(|| (c as u32 - '가' as u32) % 28)
}

// 한글로 끝나지 않는 낱말은 받침을 알 수 없어 " 글자"를 붙이고 거기에 조사를 단다('love' 글자로)
fn ro(s: &str) -> &'static str {
    match jong(s) {
        None => " 글자로",
        Some(0) | Some(8) => "로", // 받침 없음, ㄹ 받침
        Some(_) => "으로",
    }
}

fn iga(s: &str) -> &'static str {
    match jong(s) {
        None => " 글자가",
        Some(0) => "가",
        Some(_) => "이",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Term::*;

    fn p(s: &str) -> Term {
        Prefix(s.into())
    }

    #[test]
    fn 나누기() {
        assert_eq!(parse_query("떡").terms(), vec![p("떡")]);
        assert_eq!(parse_query("*떡 =물").terms(), vec![Contains("떡".into()), Exact("물".into())]);
        assert_eq!(
            parse_query("사랑 \"생명의   떡\" 믿음").terms(),
            vec![p("사랑"), Phrase("생명의 떡".into()), p("믿음")]
        );
        assert_eq!(parse_query("\"닫지 않은 구").terms(), vec![Phrase("닫지 않은 구".into())]);
        assert_eq!(parse_query("*").terms(), vec![p("*")]);
        assert!(parse_query("   ").is_empty());
    }

    #[test]
    fn 또는과_빼기() {
        let q = parse_query("떡|빵 물고기 -보리");
        assert_eq!(q.groups, vec![vec![p("떡"), p("빵")], vec![p("물고기")]]);
        assert_eq!(q.not, vec![p("보리")]);
        // | 앞뒤 띄어쓰기, 구, 셋 이상
        assert_eq!(parse_query("떡 | 빵 |\"생명의 떡\"").groups, vec![vec![p("떡"), p("빵"), Phrase("생명의 떡".into())]]);
        assert_eq!(parse_query("사랑 -\"사랑하는 자\"").not, vec![Phrase("사랑하는 자".into())]);
        // 빼기는 찾은 곳 표시에 넣지 않는다
        assert_eq!(parse_query("떡 -보리").terms(), vec![p("떡")]);
        // 짝 없는 | 와 - 하나
        assert_eq!(parse_query("| 떡 |").groups, vec![vec![p("떡")]]);
        assert_eq!(parse_query("- 떡").groups, vec![vec![p("-")], vec![p("떡")]]);
        // 빼기 뒤의 | 는 새 묶음
        assert_eq!(parse_query("떡 -보리 | 빵").groups, vec![vec![p("떡")], vec![p("빵")]]);
        assert!(parse_query("-보리").is_empty());
    }

    #[test]
    fn 설명() {
        let d = |q: &str| describe(&parse_query(q));
        assert_eq!(d("떡"), "'떡'으로 시작하는 낱말");
        assert_eq!(d("사랑"), "'사랑'으로 시작하는 낱말");
        assert_eq!(d("하나님"), "'하나님'으로 시작하는 낱말");
        assert_eq!(d("물"), "'물'로 시작하는 낱말");
        assert_eq!(d("믿음"), "'믿음'으로 시작하는 낱말");
        assert_eq!(d("예수"), "'예수'로 시작하는 낱말");
        assert_eq!(d("*떡"), "'떡'이 들어 있는 낱말");
        assert_eq!(d("=떡"), "정확히 '떡'인 낱말");
        assert_eq!(d("love"), "'love' 글자로 시작하는 낱말");
        assert_eq!(d("*G26"), "'G26' 글자가 들어 있는 낱말");
        // 끝의 문장부호는 건너뛰고, 숫자로 끝나면 읽는 법을 짐작하지 않는다
        assert_eq!(d("*떡."), "'떡.'이 들어 있는 낱말");
        assert_eq!(d("하나님!?"), "'하나님!?'으로 시작하는 낱말");
        assert_eq!(d("요한3"), "'요한3' 글자로 시작하는 낱말");
        assert_eq!(d("*..."), "'...' 글자가 들어 있는 낱말");
        assert_eq!(d("\"eternal life\""), "\"eternal life\" 글자가 그대로 이어진 곳");
        assert_eq!(
            d("떡 물고기"),
            "'떡'으로 시작하는 낱말 + '물고기'로 시작하는 낱말이 모두 들어 있는 절"
        );
        assert_eq!(d("떡|빵"), "'떡'으로 시작하는 낱말 또는 '빵'으로 시작하는 낱말이 하나라도 들어 있는 절");
        assert_eq!(
            d("떡|빵 물고기 -보리"),
            "('떡'으로 시작하는 낱말 또는 '빵'으로 시작하는 낱말) + '물고기'로 시작하는 낱말이 모두 들어 있는 절 · 빼기: '보리'로 시작하는 낱말"
        );
        assert!(d("-보리").starts_with("뺄 낱말만 있어요"));
        assert_eq!(describe_unit(&parse_query("떡 물"), Unit::Text), "'떡'으로 시작하는 낱말 + '물'로 시작하는 낱말이 모두 들어 있는 글");
    }

    #[test]
    fn 영어_설명() {
        crate::lang::set_lang(Lang::En);
        let d = |q: &str| describe(&parse_query(q));
        assert_eq!(d("bread"), "words starting with 'bread'");
        assert_eq!(d("bread fish -barley"), "Verses with all of: words starting with 'bread' + words starting with 'fish' · leaving out: words starting with 'barley'");
        assert_eq!(d("bread|loaf"), "Verses with any of: words starting with 'bread' or words starting with 'loaf'");
        crate::lang::set_lang(Lang::Ko);
    }
}
