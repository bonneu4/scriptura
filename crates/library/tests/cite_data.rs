//! 성구 표기 찾기를 실제 자료(중간 형식)에 돌려 본다(자료가 있을 때만, 손으로 돌린다).
//!   cargo test -p scriptura-library --test cite_data -- --ignored --nocapture
//! 자료마다 다음을 보여 준다.
//!   - 잡은 개수와, 고르게 뽑은 표본(앞뒤 글자와 함께)
//!   - 일상어와 겹치는 약어(약, 시, 수 …)가 괄호나 목록 밖에서 잡힌 곳: 잘못 잡았는지 눈으로 본다
//!   - "숫자:숫자"인데 잡지 않은 곳: 앞 글자별 개수와 표본

#![allow(clippy::unwrap_used)]

use scriptura_core::cite::scan;
use scriptura_library::markdown::blocks;
use std::collections::BTreeMap;

/// 일상어와 겹치는 약어
const AMBIGUOUS: [&str; 14] = ["약", "시", "수", "단", "말", "사", "아", "에", "전", "나", "암", "학", "신", "행"];

fn around(chars: &[char], start: usize, end: usize, pad: usize) -> String {
    let a = start.saturating_sub(pad);
    let e = (end + pad).min(chars.len());
    chars[a..e].iter().collect::<String>().replace('\n', " ")
}

fn check(id: &str) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let beside = root.join("../source/Scriptura-data/data");
    let data = if beside.is_dir() { beside } else { root.join("data") };
    let path = data.join("intermediate").join(id).join("data.jsonl");
    let Ok(data) = std::fs::read_to_string(&path) else {
        println!("{id}: 자료 없음");
        return;
    };
    let mut total = 0usize;
    let mut samples = Vec::new();
    let mut ambiguous = Vec::new();
    // 잡지 않은 "숫자:숫자": 앞 낱말 → (개수, 표본)
    let mut missed: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for line in data.lines().filter(|l| !l.is_empty()) {
        let v: serde_json::Value = serde_json::from_str(line).unwrap();
        let body = v["body"].as_str().unwrap_or("");
        for b in blocks(body) {
            for s in b.spans().iter().filter(|s| s.link.is_none()) {
                let chars: Vec<char> = s.text.chars().collect();
                let found = scan(&s.text);
                for c in &found {
                    total += 1;
                    let hit: String = chars[c.start..c.end].iter().collect();
                    if total % 97 == 1 {
                        samples.push(format!("[{hit}] → {}..{} · …{}…", c.from.id(), c.to.id(), around(&chars, c.start, c.end, 12)));
                    }
                    let name: String = hit.chars().take_while(|c| c.is_alphabetic()).collect();
                    let before = chars[..c.start].iter().rev().find(|c| **c != ' ');
                    if AMBIGUOUS.contains(&name.as_str()) && !matches!(before, Some('(' | ';' | ',' | '[')) {
                        ambiguous.push(format!("[{hit}] …{}…", around(&chars, c.start, c.end, 20)));
                    }
                }
                for i in 1..chars.len().saturating_sub(1) {
                    if chars[i] != ':' || !chars[i - 1].is_ascii_digit() || !chars[i + 1].is_ascii_digit() {
                        continue;
                    }
                    if found.iter().any(|c| c.start <= i && i < c.end) {
                        continue;
                    }
                    let mut s0 = i;
                    while s0 > 0 && chars[s0 - 1].is_ascii_digit() {
                        s0 -= 1;
                    }
                    let mut e = s0;
                    while e > 0 && chars[e - 1] == ' ' {
                        e -= 1;
                    }
                    let mut w = e;
                    while w > 0 && chars[w - 1] != ' ' {
                        w -= 1;
                    }
                    let word: String = chars[w..e].iter().collect();
                    let entry = missed.entry(word).or_insert_with(|| (0, around(&chars, s0, i + 3, 20)));
                    entry.0 += 1;
                }
            }
        }
    }
    println!("== {id}: 잡은 성구 {total}");
    for s in samples.iter().take(12) {
        println!("  {s}");
    }
    println!("-- 겹치는 약어가 괄호·목록 밖: {}", ambiguous.len());
    for s in ambiguous.iter().step_by((ambiguous.len() / 40).max(1)) {
        println!("  {s}");
    }
    let mut m: Vec<_> = missed.into_iter().collect();
    m.sort_by_key(|x| std::cmp::Reverse(x.1 .0));
    let missed_total: usize = m.iter().map(|x| x.1 .0).sum();
    println!("-- 잡지 않은 숫자:숫자 {missed_total} (앞 낱말 {}종)", m.len());
    for (word, (n, sample)) in m.iter().take(50) {
        println!("  {n:>5} 「{word}」 …{sample}…");
    }
}

#[test]
#[ignore]
fn 자료_전체() {
    for id in ["jusuk", "dic", "yehwa", "dicpic", "eword"] {
        check(id);
    }
}
