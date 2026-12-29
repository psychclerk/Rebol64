use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn ask_works_in_repl() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rebol"))
        .arg("-q")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn rebol");
    {
        let mut stdin = child.stdin.take().unwrap();
        writeln!(stdin, "x: ask \"name: \" print rejoin [\"got:\" x]").unwrap();
        writeln!(stdin, "jo").unwrap();
        writeln!(stdin, "quit").unwrap();
    }
    let out = child.wait_with_output().unwrap();
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("got:jo"), "stdout was: {s}");
}

#[test]
fn repl_multiline_and_echo() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rebol"))
        .arg("-q")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn rebol");
    {
        let mut stdin = child.stdin.take().unwrap();
        writeln!(stdin, "print 1 + 2").unwrap();
        writeln!(stdin, "f: func [x] [").unwrap();
        writeln!(stdin, "x * 2 ]").unwrap();
        writeln!(stdin, "print f 21").unwrap();
        writeln!(stdin, "quit").unwrap();
    }
    let out = child.wait_with_output().unwrap();
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("3\n"), "stdout was: {s}");
    assert!(s.contains("42"), "stdout was: {s}");
}
