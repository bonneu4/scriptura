//! 검증 리포트: 오류(넣을 수 없다), 경고(확인하고 넣을 수 있다), 정보.

use scriptura_core::tr;

/// 리포트에 항목별로 보여 줄 최대 줄 수
const SHOW: usize = 20;

#[derive(Default)]
pub struct Report {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub notes: Vec<String>,
}

impl Report {
    pub fn print(&self) {
        for (name, list) in [("오류", &self.errors), ("경고", &self.warnings), ("정보", &self.notes)] {
            if list.is_empty() {
                continue;
            }
            // 들여 쓴 줄은 앞 항목의 예시다
            println!("{name} {}건", list.iter().filter(|l| !l.starts_with(' ')).count());
            for line in list {
                println!("  {line}");
            }
        }
    }
}

/// 줄 번호 표기: "3줄", "line 3"
pub(super) fn line_no(n: usize) -> String {
    tr!(ko: "{n}줄", en: "line {n}")
}

/// 같은 종류의 문제를 SHOW 줄까지만 적고 나머지는 개수로 묶는다
pub(super) struct Bucket {
    title: String,
    lines: Vec<String>,
    count: usize,
}

impl Bucket {
    pub(super) fn new(title: String) -> Self {
        Self { title, lines: Vec::new(), count: 0 }
    }
    pub(super) fn add(&mut self, s: String) {
        self.count += 1;
        if self.lines.len() < SHOW {
            self.lines.push(s);
        }
    }
    pub(super) fn flush(self, out: &mut Vec<String>) {
        if self.count == 0 {
            return;
        }
        let (title, count, more) = (self.title, self.count, self.count.saturating_sub(SHOW));
        out.push(tr!(ko: "{title} {count}건", en: "{title}: {count}"));
        out.extend(self.lines.into_iter().map(|l| format!("  {l}")));
        if more > 0 {
            out.push(tr!(ko: "  … 외 {more}건", en: "  … and {more} more"));
        }
    }
}
