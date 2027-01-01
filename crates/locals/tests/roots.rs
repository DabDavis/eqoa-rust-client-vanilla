//! Every crate with a `thread_local!` takes `locals`' on Android, and none
//! names std's outright.

use std::path::{Path, PathBuf};

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// What is wrong with a crate's sources, `root` its main.rs or lib.rs.
fn wrong(root: &str, all: &[String]) -> Option<&'static str> {
    let code = || all.iter().flat_map(|s| s.lines()).filter(|l| !l.trim_start().starts_with("//"));
    if code().any(|l| l.contains("std::thread_local!")) {
        return Some("std::thread_local! named");
    }
    let takes = root.replace("\r\n", "\n").contains("#[cfg(target_os = \"android\")]\n#[macro_use]\nextern crate locals;");
    (code().any(|l| l.contains("thread_local!")) && !takes).then_some("no extern crate locals")
}

#[test]
fn every_crate_with_one_takes_locals() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut with = 0;
    for c in std::fs::read_dir(crates).unwrap().flatten().map(|e| e.path()).filter(|p| !p.ends_with("locals")) {
        let mut files = Vec::new();
        sources(&c.join("src"), &mut files);
        let all: Vec<String> = files.iter().map(|f| std::fs::read_to_string(f).unwrap()).collect();
        let root = ["src/lib.rs", "src/main.rs"].iter().find_map(|r| std::fs::read_to_string(c.join(r)).ok()).unwrap_or_default();
        assert_eq!(wrong(&root, &all), None, "{}", c.display());
        with += all.iter().any(|s| s.contains("thread_local!")) as u32;
    }
    assert!(with >= 4, "{with} found");
    // the controls
    assert!(wrong("", &["    thread_local! {".into()]).is_some());
    assert!(wrong("#[cfg(target_os = \"android\")]\n#[macro_use]\nextern crate locals;", &["std::thread_local! {".into()]).is_some());
}
