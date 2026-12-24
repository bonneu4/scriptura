//! 본문 글 다루기.
//!
//! - 서식: 본문에 쓸 수 있는 서식은 <i>…</i>(보충어) 하나뿐이다. `parse_markup`이 글자와 기울임 여부로 푼다.
//! - 어절: 띄어쓰기로 나눈 덩어리에서 앞뒤 문장부호를 뗀 것(`words`). 검색 키는 어절을 소문자로 바꾼 것(`key`).
//! - 찾은 곳 표시: `highlight`가 화면에 그릴 조각(`Run`)을 만든다. 화면은 HTML 을 받지 않고 조각만 받는다.
//!
//! 색인을 만들 때와 검색할 때 같은 함수를 써야 결과가 어긋나지 않는다.

use scriptura_core::Term;
use serde::Serialize;

/// Strong 번호 형식: H 또는 G + 숫자(앞의 0 없이) + 세분 글자(대문자 하나, 없어도 됨). 예: H7225, G26, H1254A
pub fn is_strong(s: &str) -> bool {
    let mut cs = s.chars();
    matches!(cs.next(), Some('H' | 'G')) && {
        let n = cs.as_str();
        let n = n.strip_suffix(|c: char| c.is_ascii_uppercase()).unwrap_or(n);
        !n.is_empty() && !n.starts_with('0') && n.chars().all(|c| c.is_ascii_digit())
    }
}

/// 세분 번호의 기본 번호(H1254A → H1254). 세분 글자가 없으면 None
pub fn strong_base(s: &str) -> Option<&str> {
    let b = s.strip_suffix(|c: char| c.is_ascii_uppercase())?;
    is_strong(s).then_some(b)
}

/// 줄바꿈과 겹친 띄어쓰기를 한 칸으로
fn squash(s: &str) -> Vec<char> {
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().collect()
}

/// 띄어쓰기를 하나로 줄이고 앞 `max` 글자만 남긴다(넘으면 …)
pub fn clip(s: &str, max: usize) -> String {
    let mut cs = squash(s);
    if cs.len() > max {
        cs.truncate(max);
        cs.push('…');
    }
    cs.into_iter().collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct Run {
    pub text: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub italic: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub hit: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// 서식을 푼 글자들과 글자마다의 기울임 여부
pub struct Plain {
    pub chars: Vec<char>,
    pub italic: Vec<bool>,
}

pub fn parse_markup(text: &str) -> Plain {
    let mut chars = Vec::new();
    let mut italic = Vec::new();
    let mut on = false;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if let Some(r) = rest.strip_prefix("<i>") {
            on = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("</i>") {
            on = false;
            rest = r;
        } else {
            chars.push(c);
            italic.push(on);
            rest = &rest[c.len_utf8()..];
        }
    }
    Plain { chars, italic }
}

pub fn is_punct(c: char) -> bool {
    c.is_ascii_punctuation() || "“”‘’«»…·‧—–、。「」『』（）〈〉《》".contains(c)
}

/// 어절의 글자 범위들 [시작, 끝)
pub fn words(chars: &[char]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let n = chars.len();
    let mut i = 0;
    while i < n {
        while i < n && chars[i].is_whitespace() {
            i += 1;
        }
        let start = i;
        while i < n && !chars[i].is_whitespace() {
            i += 1;
        }
        let (mut a, mut b) = (start, i);
        while a < b && is_punct(chars[a]) {
            a += 1;
        }
        while b > a && is_punct(chars[b - 1]) {
            b -= 1;
        }
        if a < b {
            out.push((a, b));
        }
    }
    out
}

pub fn key(chars: &[char]) -> String {
    chars.iter().flat_map(|c| c.to_lowercase()).collect()
}

/// 글자마다 소문자 한 글자로(글자 수를 지킨다). 구 검색과 그 표시에 쓴다.
pub fn lower_chars(chars: &[char]) -> Vec<char> {
    chars.iter().map(|c| c.to_lowercase().next().unwrap_or(*c)).collect()
}

/// 구 검색용 본문: 서식을 떼고 소문자로
pub fn plain_lower(text: &str) -> String {
    lower_chars(&parse_markup(text).chars).into_iter().collect()
}

pub fn term_key(s: &str) -> String {
    let t: Vec<char> = s.trim_matches(is_punct).chars().collect();
    key(&t)
}

/// 구 검색어의 키: 글자마다 소문자(본문의 plain_lower 와 맞춘다)
pub fn phrase_key(s: &str) -> String {
    lower_chars(&s.chars().collect::<Vec<_>>()).into_iter().collect()
}

pub fn word_matches(term: &Term, term_key: &str, word: &str) -> bool {
    match term {
        Term::Prefix(_) => word.starts_with(term_key),
        Term::Contains(_) => word.contains(term_key),
        Term::Exact(_) => word == term_key,
        Term::Phrase(_) => false,
    }
}

/// 본문을 화면 조각으로 나누고, 검색어에 맞는 어절과 구를 표시한다.
pub fn highlight(text: &str, terms: &[Term]) -> Vec<Run> {
    let p = parse_markup(text);
    let hit = hit_mask(&p.chars, terms);
    let mut runs: Vec<Run> = Vec::new();
    for i in 0..p.chars.len() {
        match runs.last_mut() {
            Some(r) if r.italic == p.italic[i] && r.hit == hit[i] => r.text.push(p.chars[i]),
            _ => runs.push(Run { text: p.chars[i].to_string(), italic: p.italic[i], hit: hit[i] }),
        }
    }
    runs
}

/// 글(서식 없음)의 한 토막: max 글자를 잘라 조각으로 나눈다. 첫 찾은 곳이 앞 max/5 글자 밖이면
/// 그 앞 max/10 글자부터 자른다. 목록은 토막을 두 줄까지만 보이므로 찾은 곳이 앞에 있어야 한다.
/// 줄바꿈과 겹친 띄어쓰기는 한 칸으로 줄이고, 잘린 쪽에는 "…"을 붙인다.
pub fn snippet(text: &str, terms: &[Term], max: usize) -> Vec<Run> {
    let chars = squash(text);
    let hit = hit_mask(&chars, terms);
    let n = chars.len();
    let start = match hit.iter().position(|h| *h) {
        Some(first) if first > max / 5 => {
            let mut s = first - max / 10;
            while s < first && chars[s] == ' ' {
                s += 1;
            }
            s
        }
        _ => 0,
    };
    let end = (start + max).min(n);
    let mut runs: Vec<Run> = Vec::new();
    if start > 0 {
        runs.push(Run { text: "…".into(), italic: false, hit: false });
    }
    for i in start..end {
        match runs.last_mut() {
            Some(r) if r.hit == hit[i] => r.text.push(chars[i]),
            _ => runs.push(Run { text: chars[i].to_string(), italic: false, hit: hit[i] }),
        }
    }
    if end < n {
        match runs.last_mut() {
            Some(r) if !r.hit => r.text.push('…'),
            _ => runs.push(Run { text: "…".into(), italic: false, hit: false }),
        }
    }
    runs
}

/// 글자마다 검색어(어절 규칙과 구)에 맞는가. 서식은 보지 않는다
pub fn hit_mask(chars: &[char], terms: &[Term]) -> Vec<bool> {
    let n = chars.len();
    let mut hit = vec![false; n];
    // 본문을 그릴 때는 거의 늘 검색어가 없다: 소문자 사본을 만들지 않는다
    if terms.is_empty() {
        return hit;
    }

    let word_terms: Vec<(&Term, String)> = terms
        .iter()
        .filter(|t| !matches!(t, Term::Phrase(_)))
        .map(|t| (t, term_key(t.text())))
        .filter(|(_, k)| !k.is_empty())
        .collect();
    if !word_terms.is_empty() {
        for (a, b) in words(chars) {
            let k = key(&chars[a..b]);
            if word_terms.iter().any(|(t, tk)| word_matches(t, tk, &k)) {
                hit[a..b].fill(true);
            }
        }
    }

    let low = lower_chars(chars);
    for t in terms {
        if let Term::Phrase(s) = t {
            let ph: Vec<char> = phrase_key(s).chars().collect();
            if ph.is_empty() || ph.len() > n {
                continue;
            }
            for i in 0..=n - ph.len() {
                if low[i..i + ph.len()] == ph[..] {
                    hit[i..i + ph.len()].fill(true);
                }
            }
        }
    }
    hit
}

#[cfg(test)]
mod tests {
    use super::*;
    use scriptura_core::parse_query;

    fn shown(text: &str, q: &str) -> String {
        highlight(text, &parse_query(q).terms())
            .into_iter()
            .map(|r| match (r.italic, r.hit) {
                (false, false) => r.text,
                (true, false) => format!("<{}>", r.text),
                (false, true) => format!("[{}]", r.text),
                (true, true) => format!("<[{}]>", r.text),
            })
            .collect()
    }

    /// 화면(src/state.ts 의 isStrong)과 같은 사례로 본다
    #[test]
    fn strong_numbers_match_the_shared_cases() {
        let cases: serde_json::Value = serde_json::from_str(include_str!("../../core/tests/shared.json")).unwrap();
        for (key, want) in [("good", true), ("bad", false)] {
            for s in cases["strong"][key].as_array().unwrap() {
                assert_eq!(is_strong(s.as_str().unwrap()), want, "{s}");
            }
        }
    }

    #[test]
    fn 서식_풀기() {
        let p = parse_markup("darkness <i>was</i> upon");
        assert_eq!(p.chars.iter().collect::<String>(), "darkness was upon");
        assert_eq!(p.italic.iter().filter(|x| **x).count(), 3);
    }

    #[test]
    fn 어절() {
        let cs: Vec<char> = "“떡을, 주라” 하시니 -".chars().collect();
        let ws: Vec<String> = words(&cs).into_iter().map(|(a, b)| cs[a..b].iter().collect()).collect();
        assert_eq!(ws, ["떡을", "주라", "하시니"]);
        let cs: Vec<char> = "prince's daughter!".chars().collect();
        let ws: Vec<String> = words(&cs).into_iter().map(|(a, b)| cs[a..b].iter().collect()).collect();
        assert_eq!(ws, ["prince's", "daughter"]);
    }

    #[test]
    fn 찾은_곳_표시() {
        assert_eq!(shown("보리떡 다섯 개와 떡을", "떡"), "보리떡 다섯 개와 [떡을]");
        assert_eq!(shown("보리떡 다섯 개와 떡을", "*떡"), "[보리떡] 다섯 개와 [떡을]");
        assert_eq!(shown("떡 떡을", "=떡"), "[떡] 떡을");
        assert_eq!(shown("나는 생명의 떡이니", "\"생명의 떡\""), "나는 [생명의 떡]이니");
        assert_eq!(shown("And God <i>was</i> good", "god"), "And [God] <was> good");
        assert_eq!(shown("darkness <i>was</i> upon", "\"ss was\""), "darkne[ss ]<[was]> upon");
    }

    #[test]
    fn 토막() {
        let s = |text: &str, q: &str, max: usize| {
            snippet(text, &parse_query(q).terms(), max)
                .into_iter()
                .map(|r| if r.hit { format!("[{}]", r.text) } else { r.text })
                .collect::<String>()
        };
        // 짧으면 그대로(줄바꿈은 한 칸)
        assert_eq!(s("가나\n\n다 떡을", "떡", 40), "가나 다 [떡을]");
        // 길면 찾은 곳이 맨 앞 가까이 오게 자른다
        let long = format!("{} 떡을 {}", "가".repeat(50), "나".repeat(50));
        assert_eq!(s(&long, "떡", 20), format!("…가 [떡을] {}…", "나".repeat(15)));
        // 찾은 곳이 없으면 앞에서부터
        assert_eq!(s(&long, "없음", 5), "가가가가가…");
        // 짧은 글이라도 찾은 곳이 뒤에 있으면 그 앞에서부터(띄어쓰기로 시작하지 않는다)
        assert_eq!(s(&format!("{} 떡", "가".repeat(30)), "떡", 10), "…[떡]");
        assert_eq!(s(&format!("{} 떡을", "가".repeat(30)), "떡", 100), format!("…{} [떡을]", "가".repeat(9)));
    }
}
