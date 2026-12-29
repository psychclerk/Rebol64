use rebol64::eval::{run, Eval};

fn out(src: &str) -> String {
    let mut ev = Eval::new();
    match run(src, &mut ev) {
        Ok(_) | Err(_) => ev.out,
    }
}

fn err(src: &str) -> String {
    let mut ev = Eval::new();
    match run(src, &mut ev) {
        Err(e) => e.message,
        Ok(_) => String::new(),
    }
}

#[test]
fn hello_world() {
    assert_eq!(out("REBOL [] print \"Hello World!\""), "Hello World!\n");
}

#[test]
fn crash_course_arithmetic() {
    assert_eq!(out("print (10 + 12) / 2"), "11.0\n");
    assert_eq!(out("print 10 + (12 / 2)"), "16.0\n");
}

#[test]
fn crash_course_fizzbuzz() {
    let src = "repeat i 100 [j: \"\" if i % 3 = 0 [j: \"fizz\"] if i % 5 = 0 [j: join j \"buzz\"] if j = \"\" [j: i] print j]";
    let o = out(src);
    let lines: Vec<&str> = o.lines().collect();
    assert_eq!(lines.len(), 100);
    assert_eq!(lines[0], "1");
    assert_eq!(lines[2], "fizz");
    assert_eq!(lines[4], "buzz");
    assert_eq!(lines[14], "fizzbuzz");
    assert_eq!(lines[99], "buzz");
}

#[test]
fn quick_start_file_roundtrip() {
    let dir = std::env::temp_dir().join(format!("rebol64-diff-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("mydata.txt");
    let p = format!("%{}", f.display());
    let src = format!(
        "write {p} \"This is some text that I want to save for later.\" print read {p} probe read {p}"
    );
    assert_eq!(
        out(&src),
        "This is some text that I want to save for later.\n\"This is some text that I want to save for later.\"\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn quick_start_save_load_block() {
    let dir = std::env::temp_dir().join(format!("rebol64-diff2-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("mycontacts");
    let p = format!("%{}", f.display());
    let src = format!(
        "save {p} [\"John\" \"Bill\" \"Jane\" \"Ron\" \"Sue\"] probe load {p}"
    );
    assert_eq!(out(&src), "[\"John\" \"Bill\" \"Jane\" \"Ron\" \"Sue\"]\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rejoin_and_join() {
    assert_eq!(out("y: \"hello\" z: \"world\" print rejoin [y z]"), "helloworld\n");
    assert_eq!(out("print join \"hello\" \"world\""), "helloworld\n");
    assert_eq!(out("print rejoin [\"Matches: \" 3]"), "Matches: 3\n");
}

#[test]
fn bottles_of_beer_forever() {
    let src = "count: 99 forever [print rejoin [count \" bottles of beer on the wall\"] count: count - 1 if count = 0 [break]]";
    let o = out(src);
    let lines: Vec<&str> = o.lines().collect();
    assert_eq!(lines.len(), 99);
    assert_eq!(lines[0], "99 bottles of beer on the wall");
    assert_eq!(lines[98], "1 bottles of beer on the wall");
}

#[test]
fn veggie_block_paths() {
    let src = "veggie: [\"carrot\" \"nope\" \"yes\" \"note1\"] print rejoin [\"Veggie: \" veggie/1] print rejoin [\"Matches: \" veggie/3] print rejoin [\"Note 1: \" veggie/4]";
    assert_eq!(out(src), "Veggie: carrot\nMatches: yes\nNote 1: note1\n");
}

#[test]
fn parse_string_split() {
    assert_eq!(out("probe parse \"a b c\" \" \""), "[\"a\" \"b\" \"c\"]\n");
}

#[test]
fn uppercase_to_string() {
    assert_eq!(
        out("print rejoin [\"word: \" (uppercase to-string \"hello\")]"),
        "word: HELLO\n"
    );
}

#[test]
fn crash_course_series() {
    assert_eq!(out("b: [3 1 2] sort b print b"), "1 2 3\n");
    assert_eq!(out("s: \"abc\" print length? s print first s"), "3\na\n");
}

#[test]
fn interactive_stubs() {
    assert_eq!(out("alert \"hello\""), "hello\n");
}

#[test]
fn learn_rebol_pdf_snippets() {
    assert_eq!(out("n: 10 print either n > 20 [\"greater\"] [\"not greater\"]"), "not greater\n");
    assert_eq!(out("string: copy \"hello\" probe append string \" there\""), "\"hello there\"\n");
    assert_eq!(
        out("names: [\"John\" \"Bill\" \"Jane\"] foreach name names [print name]"),
        "John\nBill\nJane\n"
    );
    assert_eq!(
        out("names: copy [\"Bill\" \"John\"] insert names \"Lee\" append names \"George\" sort names print names"),
        "Bill George John Lee\n"
    );
    assert_eq!(out("probe parse \"a,b;c\" \",;\""), "[\"a\" \"b\" \"c\"]\n");
    assert_eq!(out("if 1 < 2 [print \"yes\"]"), "yes\n");
    assert_eq!(out("blk: [1 2 3] print length? blk print first blk print last blk"), "3\n1\n3\n");
}

#[test]
fn for_loop() {
    let o = out("for counter 1 10 1 [print counter]");
    assert_eq!(o.lines().count(), 10);
    assert_eq!(o.lines().next(), Some("1"));
    let o2 = out("for i 10 1 -2 [print i]");
    assert_eq!(o2.lines().collect::<Vec<_>>(), vec!["10", "8", "6", "4", "2"]);
}
