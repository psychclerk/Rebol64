use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

fn run_example(path: &str) -> (String, String) {
    let (tx, rx) = mpsc::channel();
    let p = path.to_string();
    std::thread::spawn(move || {
        let mut child = Command::new(env!("CARGO_BIN_EXE_rebol"))
            .arg("-q")
            .arg(&p)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn rebol");
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(b"test\nyes\n42\nhello\n");
        }
        let out = child.wait_with_output().expect("wait");
        let _ = tx.send((String::from_utf8_lossy(&out.stdout).to_string(), String::from_utf8_lossy(&out.stderr).to_string()));
    });
    match rx.recv_timeout(Duration::from_secs(10)) {
        Ok(v) => v,
        Err(_) => (String::new(), "TIMEOUT".to_string()),
    }
}

#[test]
fn library_examples_smoke() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/library");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().map(|x| x == "r").unwrap_or(false))
        .collect();
    files.sort();
    assert!(files.len() >= 20, "expected a comprehensive example set");
    let mut failures = Vec::new();
    for f in &files {
        let (stdout, stderr) = run_example(f.to_str().unwrap());
        let combined = format!("{stdout}{stderr}");
        if combined.contains("**") || combined.contains("TIMEOUT") {
            failures.push(format!("{}: {}", f.display(), combined.lines().next().unwrap_or("")));
        }
    }
    assert!(failures.is_empty(), "failing examples:\n{}", failures.join("\n"));
}

#[test]
fn wordfreq_example_output() {
    let (stdout, _) = run_example(&format!("{}/examples/wordfreq.r", env!("CARGO_MANIFEST_DIR")));
    assert_eq!(
        stdout,
        "brown 1\ndog 1\nfox 2\njumps 1\nlazy 1\nover 1\nquick 1\nthe 3\n"
    );
}

#[test]
fn keyword_test_suite_all_pass() {
    let (stdout, stderr) = run_example(&format!("{}/examples/test.r", env!("CARGO_MANIFEST_DIR")));
    let combined = format!("{stdout}{stderr}");
    assert!(!combined.contains("FAIL"), "failures:\n{}", combined);
    assert!(combined.contains("== 0 failures"), "missing summary: {}", combined);
    let passes = combined.lines().filter(|l| l.starts_with("PASS")).count();
    assert!(passes >= 150, "expected >=150 checks, got {}", passes);
}
