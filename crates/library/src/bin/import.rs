//! 자료 넣기(명령줄): 중간 형식 폴더를 검증하고 자료 서가에 자료 파일을 만든다.
//!
//! 사용법: scriptura-import <중간 형식 폴더> [--yes] [--replace] [--library <폴더>]
//!   --yes       경고가 있어도 넣는다(경고를 확인했을 때만)
//!   --replace   같은 ID 의 자료가 있으면 바꾼다(앱을 닫고 실행)
//!   --library   자료 서가 폴더(기본: 사용자 데이터 폴더/app.scriptura.desktop/library)
//!
//! 끝 코드: 0 넣음 · 1 오류 · 2 사용법 틀림 · 3 경고 확인 필요

use scriptura_library::import::{check, write};
use scriptura_library::{library_dir, EXT};
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut src: Option<PathBuf> = None;
    let mut yes = false;
    let mut replace = false;
    let mut lib = library_dir();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--yes" => yes = true,
            "--replace" => replace = true,
            "--library" => match args.next() {
                Some(p) => lib = PathBuf::from(p),
                None => return usage(),
            },
            _ if src.is_none() && !a.starts_with("--") => src = Some(PathBuf::from(a)),
            _ => return usage(),
        }
    }
    let Some(src) = src else { return usage() };

    println!("검증: {}", src.display());
    let (report, prepared) = check(&src);
    report.print();
    let Some(prepared) = prepared else {
        println!("오류가 있어 넣지 않았어요.");
        return ExitCode::from(1);
    };
    if !report.warnings.is_empty() && !yes {
        println!("경고를 확인한 뒤 --yes 를 붙여 다시 실행하세요.");
        return ExitCode::from(3);
    }

    let file = lib.join(format!("{}.{EXT}", prepared.manifest.id));
    match write(&prepared, &file, replace) {
        Ok(()) => {
            println!("넣었어요: {}", file.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            println!("{e}");
            ExitCode::from(1)
        }
    }
}

fn usage() -> ExitCode {
    eprintln!("사용법: scriptura-import <중간 형식 폴더> [--yes] [--replace] [--library <폴더>]");
    ExitCode::from(2)
}
