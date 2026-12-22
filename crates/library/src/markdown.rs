//! 자료 본문 마크다운(사전, 주석, 문헌) → 화면이 그릴 덩어리.
//!
//! 화면에는 HTML 을 넘기지 않는다. 여기서 정해진 서식만 풀어 덩어리(Block)와 조각(Span)으로 넘긴다.
//!   덩어리: 제목(# ~ ######), 목록(- 또는 1.), 인용(> ), 문단(빈 줄로 나눔, 줄바꿈은 그대로 둔다),
//!           그림(한 줄에 ![설명](media:파일이름) 하나)
//!   조각: **굵게**, *기울임*, [글자](ref:JHN 3:16) · [글자](item:자료/키) 링크, \ 이스케이프
//!   그 밖의 표기(HTML, 다른 링크)는 글자 그대로 둔다.

use crate::text::{clip, hit_mask};
use scriptura_core::{cite::scan, parse_usfm_range, Term, VerseRef};
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(optional_fields))]
pub struct Span {
    pub text: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub italic: bool,
    /// "ref:JHN 3:16" 또는 "item:eword/H7225"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// 검색어에 맞는 곳(mark_hits 가 표시한다)
    #[serde(default, skip_serializing_if = "is_false")]
    pub hit: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Block {
    Heading { level: u8, spans: Vec<Span> },
    Item { spans: Vec<Span> },
    Quote { spans: Vec<Span> },
    Para { spans: Vec<Span> },
    /// 자료에 담긴 그림. name = media 파일 이름
    Image { name: String, alt: String },
}

impl Block {
    pub(crate) fn spans_vec_mut(&mut self) -> Option<&mut Vec<Span>> {
        match self {
            Block::Heading { spans, .. } | Block::Item { spans } | Block::Quote { spans } | Block::Para { spans } => Some(spans),
            Block::Image { .. } => None,
        }
    }

    pub fn spans_mut(&mut self) -> &mut [Span] {
        self.spans_vec_mut().map_or(&mut [], |s| s.as_mut_slice())
    }

    pub fn spans(&self) -> &[Span] {
        match self {
            Block::Heading { spans, .. } | Block::Item { spans } | Block::Quote { spans } | Block::Para { spans } => spans,
            Block::Image { .. } => &[],
        }
    }
}

pub fn blocks(md: &str) -> Vec<Block> {
    let mut out = Vec::new();
    let mut para: Vec<&str> = Vec::new();
    let flush = |para: &mut Vec<&str>, out: &mut Vec<Block>| {
        if !para.is_empty() {
            out.push(Block::Para { spans: spans(&para.join("\n")) });
            para.clear();
        }
    };
    for line in md.lines() {
        let t = line.trim_end();
        if t.trim().is_empty() {
            flush(&mut para, &mut out);
            continue;
        }
        if let Some((alt, name)) = image(t) {
            flush(&mut para, &mut out);
            out.push(Block::Image { name, alt });
        } else if let Some((level, rest)) = heading(t) {
            flush(&mut para, &mut out);
            out.push(Block::Heading { level, spans: spans(rest) });
        } else if let Some(rest) = t.strip_prefix("> ").or_else(|| (t == ">").then_some("")) {
            flush(&mut para, &mut out);
            match out.last_mut() {
                Some(Block::Quote { spans: prev }) if !rest.is_empty() => {
                    prev.push(Span { text: "\n".into(), bold: false, italic: false, link: None, hit: false });
                    prev.extend(spans(rest));
                }
                _ if rest.is_empty() => {}
                _ => out.push(Block::Quote { spans: spans(rest) }),
            }
        } else if let Some(rest) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            flush(&mut para, &mut out);
            out.push(Block::Item { spans: spans(rest) });
        } else if ordered(t) {
            flush(&mut para, &mut out);
            out.push(Block::Item { spans: spans(t) });
        } else {
            para.push(t);
        }
    }
    flush(&mut para, &mut out);
    out
}

fn heading(t: &str) -> Option<(u8, &str)> {
    let n = t.chars().take_while(|&c| c == '#').count();
    if (1..=6).contains(&n) {
        t[n..].strip_prefix(' ').map(|r| (n as u8, r.trim()))
    } else {
        None
    }
}

/// 줄 전체가 "![설명](media:이름)" 이면 (설명, 이름)
fn image(t: &str) -> Option<(String, String)> {
    let chars: Vec<char> = t.trim().strip_prefix('!')?.chars().collect();
    if chars.first() != Some(&'[') {
        return None;
    }
    let (alt, target, next) = link_at(&chars, 0)?;
    let name = target.strip_prefix("media:")?;
    (next == chars.len() && !name.is_empty()).then(|| (alt, name.to_string()))
}

/// "1. …" 꼴 (번호는 글자로 남긴다)
fn ordered(t: &str) -> bool {
    let d = t.chars().take_while(char::is_ascii_digit).count();
    d > 0 && t[d..].starts_with(". ")
}

fn link_ok(target: &str) -> bool {
    target.starts_with("ref:") || target.starts_with("item:")
}

pub fn spans(s: &str) -> Vec<Span> {
    let chars: Vec<char> = s.chars().collect();
    let mut out: Vec<Span> = Vec::new();
    let mut buf = String::new();
    let (mut bold, mut italic) = (false, false);
    let push = |out: &mut Vec<Span>, buf: &mut String, bold: bool, italic: bool, link: Option<String>| {
        if buf.is_empty() {
            return;
        }
        if let Some(last) = out.last_mut() {
            if link.is_none() && last.link.is_none() && last.bold == bold && last.italic == italic {
                last.text.push_str(buf);
                buf.clear();
                return;
            }
        }
        out.push(Span { text: std::mem::take(buf), bold, italic, link, hit: false });
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' && i + 1 < chars.len() && chars[i + 1].is_ascii_punctuation() {
            buf.push(chars[i + 1]);
            i += 2;
            continue;
        }
        if c == '*' && chars.get(i + 1) == Some(&'*') {
            push(&mut out, &mut buf, bold, italic, None);
            bold = !bold;
            i += 2;
            continue;
        }
        if c == '*' {
            push(&mut out, &mut buf, bold, italic, None);
            italic = !italic;
            i += 1;
            continue;
        }
        if c == '[' {
            if let Some((text, target, next)) = link_at(&chars, i) {
                if link_ok(&target) {
                    push(&mut out, &mut buf, bold, italic, None);
                    let mut t = text;
                    push(&mut out, &mut t, bold, italic, Some(target));
                } else {
                    buf.push_str(&text);
                }
                i = next;
                continue;
            }
        }
        buf.push(c);
        i += 1;
    }
    push(&mut out, &mut buf, bold, italic, None);
    out
}

/// chars[i] = '[' 에서 "[글자](대상)" 을 읽는다. 글자 안의 \ 이스케이프는 푼다.
fn link_at(chars: &[char], i: usize) -> Option<(String, String, usize)> {
    let mut j = i + 1;
    let mut text = String::new();
    while j < chars.len() && chars[j] != ']' {
        if chars[j] == '\\' && j + 1 < chars.len() {
            j += 1;
        }
        text.push(chars[j]);
        j += 1;
    }
    if chars.get(j + 1) != Some(&'(') {
        return None;
    }
    let close = (j + 2..chars.len()).find(|&k| chars[k] == ')')?;
    let target: String = chars[j + 2..close].iter().collect();
    Some((text, target.trim().to_string(), close + 1))
}

/// "ref:JHN 3:16", "ref:JHN 3:16-4:2" 꼴의 링크 대상
fn ref_target(a: &VerseRef, b: &VerseRef) -> String {
    let head = format!("ref:{}", a.usfm());
    if a == b {
        head
    } else {
        format!("{head}-{}", b.cv())
    }
}

/// 링크가 아닌 글 속의 성구 표기를 `ref:` 링크 조각으로 나눈다. 돌려주는 값 = 새로 만든 링크 수.
/// 무엇을 성구로 보는지는 scriptura_core::cite 를 본다.
pub fn link_cites(blocks: &mut [Block]) -> usize {
    let mut made = 0;
    for block in blocks {
        let Some(spans) = block.spans_vec_mut() else { continue };
        let mut out: Vec<Span> = Vec::with_capacity(spans.len());
        for span in spans.drain(..) {
            let found = if span.link.is_none() { scan(&span.text) } else { Vec::new() };
            if found.is_empty() {
                out.push(span);
                continue;
            }
            let chars: Vec<char> = span.text.chars().collect();
            let piece = |a: usize, b: usize, link: Option<String>| Span {
                text: chars[a..b].iter().collect(),
                bold: span.bold,
                italic: span.italic,
                link,
                hit: false,
            };
            let mut last = 0;
            for c in found {
                if c.start > last {
                    out.push(piece(last, c.start, None));
                }
                out.push(piece(c.start, c.end, Some(ref_target(&c.from, &c.to))));
                last = c.end;
                made += 1;
            }
            if last < chars.len() {
                out.push(piece(last, chars.len(), None));
            }
        }
        *spans = out;
    }
    made
}

/// 검색어에 맞는 곳을 조각으로 나눠 hit 로 표시한다(링크 글자도). 맞는지는 text::hit_mask 로 본다.
/// 조각마다 따로 보므로 서식 경계를 넘는 구는 표시하지 않는다.
pub fn mark_hits(blocks: &mut [Block], terms: &[Term]) {
    if terms.is_empty() {
        return;
    }
    for block in blocks {
        let Some(spans) = block.spans_vec_mut() else { continue };
        let mut out: Vec<Span> = Vec::with_capacity(spans.len());
        for span in spans.drain(..) {
            let chars: Vec<char> = span.text.chars().collect();
            let mask = hit_mask(&chars, terms);
            if !mask.contains(&true) {
                out.push(span);
                continue;
            }
            let mut a = 0;
            while a < chars.len() {
                let mut b = a;
                while b < chars.len() && mask[b] == mask[a] {
                    b += 1;
                }
                out.push(Span { text: chars[a..b].iter().collect(), hit: mask[a], link: span.link.clone(), ..span });
                a = b;
            }
        }
        *spans = out;
    }
}

/// 본문의 글자만(서식, 링크 대상, 그림을 뺀다). 덩어리마다 한 줄. 통합 검색의 색인과 토막에 쓴다
pub fn plain_text(md: &str) -> String {
    blocks(md)
        .iter()
        .filter(|b| !matches!(b, Block::Image { .. }))
        .map(|b| b.spans().iter().map(|s| s.text.as_str()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

/// 본문이 언급하는 기준 절 범위들(원본의 성구 링크 + 글 속 표기, 겹치면 하나)과 글 속 표기의 수.
/// 기준 장절에 없는 링크는 뺀다.
pub fn mentions(md: &str) -> (BTreeSet<(u32, u32)>, usize) {
    let mut bs = blocks(md);
    let written = link_cites(&mut bs);
    let ranges = bs
        .iter()
        .flat_map(|b| b.spans())
        .filter_map(|s| s.link.as_deref()?.strip_prefix("ref:"))
        .filter_map(parse_usfm_range)
        .filter(|(a, b)| a.in_basis() && b.in_basis())
        .map(|(a, b)| (a.id(), b.id()))
        .collect();
    (ranges, written)
}

pub fn links(md: &str) -> Vec<String> {
    blocks(md).iter().flat_map(|b| b.spans()).filter_map(|s| s.link.clone()).collect()
}

pub fn images(md: &str) -> Vec<String> {
    blocks(md)
        .into_iter()
        .filter_map(|b| match b {
            Block::Image { name, .. } => Some(name),
            _ => None,
        })
        .collect()
}

/// 목록에 보일 첫머리: 첫 문단(그림과 제목, 굵은 이름표 줄은 건너뛴다)의 앞 `max` 글자
pub fn preview(md: &str, max: usize) -> String {
    let bs = blocks(md);
    let Some(b) = bs.iter().find(|b| matches!(b, Block::Para { spans } if !spans.first().is_some_and(|s| s.bold))) else {
        return String::new();
    };
    clip(&b.spans().iter().map(|s| s.text.as_str()).collect::<String>(), max)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(text: &str) -> Span {
        Span { text: text.into(), bold: false, italic: false, link: None, hit: false }
    }

    #[test]
    fn 찾은_곳과_글자만() {
        let md = "## 제목\n\n**사랑은** 오래 참고 [사랑의 장](ref:1CO 13:1)\n\n![그림](media:a.jpg)\n\n- 끝";
        assert_eq!(plain_text(md), "제목\n사랑은 오래 참고 사랑의 장\n끝");
        let mut b = blocks(md);
        mark_hits(&mut b, &scriptura_core::parse_query("사랑").terms());
        let s = b[1].spans();
        // 서식과 링크는 그대로 두고 맞는 어절만 나눈다
        assert_eq!(s[0], Span { text: "사랑은".into(), bold: true, italic: false, link: None, hit: true });
        assert_eq!(s[1], plain(" 오래 참고 "));
        assert_eq!((s[2].text.as_str(), s[2].hit, s[2].link.is_some()), ("사랑의", true, true));
        assert_eq!((s[3].text.as_str(), s[3].hit, s[3].link.is_some()), (" 장", false, true));
        assert!(b[0].spans().iter().all(|s| !s.hit));
    }

    #[test]
    fn 덩어리() {
        let b = blocks("**원어** אָב · H1\n\n## 한글 풀이\n\n첫 줄\n둘째 줄\n\n- 목록\n1. 번호\n\n> 인용\n> 둘째\n\n#### 4단계");
        assert_eq!(b.len(), 7);
        assert!(matches!(&b[5], Block::Quote { spans } if spans.iter().map(|s| s.text.as_str()).collect::<String>() == "인용\n둘째"));
        assert!(matches!(&b[6], Block::Heading { level: 4, .. }));
        assert!(matches!(&b[1], Block::Heading { level: 2, spans } if spans == &[plain("한글 풀이")]));
        assert!(matches!(&b[2], Block::Para { spans } if spans == &[plain("첫 줄\n둘째 줄")]));
        assert!(matches!(&b[3], Block::Item { spans } if spans == &[plain("목록")]));
        assert!(matches!(&b[4], Block::Item { spans } if spans == &[plain("1. 번호")]));
    }

    #[test]
    fn 그림() {
        let md = "![설명 \\[1\\]](media:a.jpg)\n\n**분류** 기도\n\n첫  문단\n이어짐\n\n글 ![줄 안](media:b.jpg)";
        let b = blocks(md);
        assert_eq!(b[0], Block::Image { name: "a.jpg".into(), alt: "설명 [1]".into() });
        // 줄 안의 그림은 받지 않는다(글자만 남는다)
        assert_eq!(images(md), ["a.jpg"]);
        assert_eq!(preview(md, 100), "첫 문단 이어짐");
        assert_eq!(preview(md, 3), "첫 문…");
        assert!(images("![밖](https://x/a.jpg)").is_empty());
    }

    #[test]
    fn 성구_표기를_링크로() {
        let mut b = blocks("**골 1:16** 참조(히 1:2; 3:1~4:2) [요 3:16](ref:JHN 3:16) 끝");
        assert_eq!(link_cites(&mut b), 3);
        let s = b[0].spans();
        // 서식은 그대로, 원래 있던 링크는 건드리지 않는다
        assert_eq!(s[0], Span { text: "골 1:16".into(), bold: true, italic: false, link: Some("ref:COL 1:16".into()), hit: false });
        assert_eq!(s[1], plain(" 참조("));
        assert_eq!(s[2].link.as_deref(), Some("ref:HEB 1:2"));
        assert_eq!((s[4].text.as_str(), s[4].link.as_deref()), ("3:1~4:2", Some("ref:HEB 3:1-4:2")));
        assert_eq!(s[6].link.as_deref(), Some("ref:JHN 3:16"));
        assert_eq!(s.iter().map(|x| x.text.as_str()).collect::<String>(), "골 1:16 참조(히 1:2; 3:1~4:2) 요 3:16 끝");
        // 언급: 링크와 표기를 합치고, 겹치는 것은 하나, 기준에 없는 절은 뺀다
        let (m, written) = mentions("요 3:16 [요 3:16](ref:JHN 3:16) [없음](ref:JHN 99:1) [장](ref:JHN 3:1-36)");
        assert_eq!(m.into_iter().collect::<Vec<_>>(), [(43003001, 43003036), (43003016, 43003016)]);
        assert_eq!(written, 1);
    }

    #[test]
    fn 조각() {
        let s = spans(r"**원어** 사랑\<[요 5:42](ref:JHN 5:42)\> *기울임* [밖](https://x) 2\*3");
        assert_eq!(s[0], Span { text: "원어".into(), bold: true, italic: false, link: None, hit: false });
        assert_eq!(s[1], plain(" 사랑<"));
        assert_eq!(s[2], Span { text: "요 5:42".into(), bold: false, italic: false, link: Some("ref:JHN 5:42".into()), hit: false });
        assert_eq!(s[3], plain("> "));
        assert_eq!(s[4], Span { text: "기울임".into(), bold: false, italic: true, link: None, hit: false });
        // 받지 않는 링크는 글자만 남는다
        assert_eq!(s[5], plain(" 밖 2*3"));
        assert_eq!(links("[a](ref:GEN 1:1) [b](item:strongh/H1)"), ["ref:GEN 1:1", "item:strongh/H1"]);
    }
}
