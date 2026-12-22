//! 품사 코드 풀이를 원어분석 중간 형식 전체에 돌려 본다(자료가 있을 때만, 손으로 돌린다).
//!   cargo test -p scriptura-library --test morph_data -- --ignored --nocapture
//! OSHB(oshb)·공인본문(tr)의 코드가 모두 풀리는지 본다. 풀리지 않는 코드를 보여 주고 실패한다.

#![allow(clippy::unwrap_used)]

use scriptura_core::morph::{expand, Scheme};
use std::collections::{BTreeMap, BTreeSet};

fn all_expand(id: &str, s: Scheme) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let beside = root.join("../source/Scriptura-data/data");
    let data = if beside.is_dir() { beside } else { root.join("data") };
    let path = data.join("intermediate").join(id).join("data.jsonl");
    let Ok(data) = std::fs::read_to_string(&path) else {
        println!("{id}: 자료 없음({})", path.display());
        return;
    };
    let (mut total, mut kinds) = (0usize, BTreeSet::new());
    let mut failed: BTreeMap<String, usize> = BTreeMap::new();
    for line in data.lines().filter(|l| !l.is_empty()) {
        let v: serde_json::Value = serde_json::from_str(line).unwrap();
        for w in v["words"].as_array().unwrap() {
            let Some(code) = w["morph"].as_str() else { continue };
            total += 1;
            kinds.insert(code.to_string());
            if expand(s, code).is_none() {
                *failed.entry(code.to_string()).or_default() += 1;
            }
        }
    }
    println!("== {id}: 코드 {total}(서로 다른 {}), 풀지 못함 {}", kinds.len(), failed.values().sum::<usize>());
    for (c, n) in failed.iter().take(60) {
        println!("  못 풂 {n:>5}  {c}");
    }
    assert!(failed.is_empty(), "{id}: 풀지 못한 코드가 있어요");
}

#[test]
#[ignore]
fn 원어분석_전체() {
    all_expand("oshb", Scheme::Oshb);
    all_expand("tr", Scheme::Robinson);
}
