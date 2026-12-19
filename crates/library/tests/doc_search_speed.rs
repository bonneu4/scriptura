//! 통합 검색의 빠르기를 실제 자료 서가로 잰다(손으로 돌린다. 자료 파일은 읽기만 한다).
//!   cargo test --release -p scriptura-library --test doc_search_speed -- --ignored --nocapture
//! 서가 폴더는 SCRIPTURA_LIBRARY, 없으면 앱의 서가. 검색어마다 자료별 찾은 수와 걸린 시간, 모두 합친 시간을 보인다.

use scriptura_core::parse_query;
use scriptura_library::{library_dir, Library};
use std::time::Instant;

const QUERIES: [&str; 6] = ["니고데모", "조선", "*장", "\"하나님의 사랑\"", "사랑 믿음", "a"];

#[test]
#[ignore]
fn 통합_검색_빠르기() {
    let t = Instant::now();
    let lib = Library::load(&library_dir());
    println!("서가 열기 {:?} (자료 {}개)", t.elapsed(), lib.stores.len());
    for q in QUERIES {
        let query = parse_query(q);
        let all = Instant::now();
        let mut slow = Vec::new();
        let mut found = 0;
        for s in lib.stores.iter().filter(|s| s.has_texts()) {
            let t = Instant::now();
            let n = s.search_docs(&query).unwrap().len();
            let ms = t.elapsed().as_millis();
            found += n;
            if ms >= 20 {
                slow.push(format!("{} {n}개 {ms}ms", s.info.id));
            }
        }
        println!("{q:<14} 찾은 글 {found:>7}, 모두 {:>5}ms  느린 자료: {}", all.elapsed().as_millis(), slow.join(" · "));
    }
}
