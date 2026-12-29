use rebol64::eval::{run, Eval};
use rebol64::value::Value;

#[test]
fn api_reference_words_all_bound() {
    let api = include_str!("data/rebol_view_api.txt");
    let words: Vec<&str> = api.split_whitespace().collect();
    let mut ev = Eval::new();
    let mut missing = Vec::new();
    for w in &words {
        let src = format!("value? '{}", w);
        match run(&src, &mut ev) {
            Ok(Value::Logic(true)) => {}
            _ => missing.push(w.to_string()),
        }
    }
    assert!(
        missing.is_empty(),
        "unbound API words ({} of {}): {}",
        missing.len(),
        words.len(),
        missing.join(" ")
    );
}

#[test]
fn report_stub_words() {
    let ev = Eval::new();
    let mut stubs: Vec<&String> = Vec::new();
    let mut natives = 0usize;
    for (k, v) in ev.global.iter() {
        if let Value::Native(n) = v {
            natives += 1;
            if n.name == "stub" {
                stubs.push(k);
            }
        }
    }
    stubs.sort();
    println!("natives={natives} stubs={}", stubs.len());
    for s in &stubs {
        println!("STUB {s}");
    }
}

fn out(src: &str) -> String {
    let mut ev = Eval::new();
    let _ = run(src, &mut ev);
    ev.out
}

fn out_shared(src: &str, ev: &mut Eval) -> String {
    match run(src, ev) {
        Err(e) => eprintln!("ERR {src} => {}", e.message),
        _ => {}
    }
    std::mem::take(&mut ev.out)
}

#[test]
fn key_refinements_work() {
    let mut sev = Eval::new();
    let mut out = |src: &str| out_shared(src, &mut sev);
    assert_eq!(out("print sort/reverse [3 1 2]"), "3 2 1\n");
    assert_eq!(out("print replace/all \"aaa\" \"a\" \"b\""), "bbb\n");
    assert_eq!(out("print trim/head \"  x  \""), "x  \n");
    assert_eq!(out("print trim/tail \"  x  \""), "  x\n");
    assert_eq!(out("print trim/all \"a b  c \""), "abc\n");
    assert_eq!(out("print uppercase/part \"hello\" 2"), "HEllo\n");
    assert_eq!(out("print mold/only [1 2 3]"), "1 2 3\n");
    assert_eq!(out("print find/case \"ABC\" \"c\""), "none\n");
    assert_eq!(out("print mold compose [1 (2 + 3) \"x\"]"), "[1 5 \"x\"]\n");
    assert_eq!(out("print mold compose/deep [[1 (2)]]"), "[[1 2]]\n");
    assert_eq!(out("print mold reduce [1 + 2 3]"), "[3 3]\n");
    assert_eq!(out("y: now/year print (y >= 2024)"), "true\n");
    assert_eq!(out("r: random/only [1 2 3] print (r > 0)"), "true\n");
    assert_eq!(out("print round/to 7.3 5"), "5\n");
    assert_eq!(out("print round/down 7.9"), "7\n");
    assert_eq!(out("case/all [1 > 2 [print \"a\"] 2 > 1 [print \"b\"] 3 > 2 [print \"c\"]]"), "b\nc\n");
    assert_eq!(out("switch/all 2 [1 [print \"x\"] 2 [print \"y\"] 2 [print \"z\"]]"), "y\nz\n");
    assert_eq!(out("print catch/name [throw 42] 'x"), "42\n");
    assert_eq!(out("print mold copy/part [1 2 3 4] 2"), "[1 2]\n");
    assert_eq!(out("b: [1] insert/dup b 9 3 print mold b"), "[9 9 9 1]\n");
    assert_eq!(out("b: [1 2 3] remove/part b 2 print mold b"), "[3]\n");
    assert_eq!(out("b: [1 2 3] change/part b [8 9] 2 print mold b"), "[8 9 3]\n");
    assert_eq!(out("print select [a 1 b 2] 'b"), "2\n");
    assert_eq!(out("print mold append/only [1] [2 3]"), "[1 [2 3]]\n");
    assert_eq!(out("print mold repend [1] 2 + 3"), "[1 5]\n");
    assert_eq!(out("print length? extract [1 2 3 4] 2"), "2\n");
    assert_eq!(out("b: [1 2 3 4] remove-each x b [even? x] print mold b"), "[1 3]\n");
    assert_eq!(out("print mold map-each x [1 2 3] [x * 10]"), "[10 20 30]\n");
    assert_eq!(out("x: 5 default x 9 print x"), "5\n");
    assert_eq!(out("default zz 9 print zz"), "9\n");
    assert_eq!(out("c: 0 loop 3 [c: c + 1] print c"), "3\n");
    assert_eq!(out("c: 0 repeat i 3 [c: c + 1] print c"), "3\n");
    assert_eq!(out("i: 0 foreach x [1 2 3] [i: i + x] print i"), "6\n");
    assert_eq!(out("print error? try [1 / 0]"), "true\n");
    assert_eq!(out("print attempt [1 / 0]"), "none\n");
    assert_eq!(out("b: [7 8] print first+ b"), "7\n");
    assert_eq!(out("i: 5 ++ i print i"), "6\n");
    assert_eq!(out("i: 5 -- i print i"), "4\n");
    assert_eq!(out("print any [false 1 none]"), "1\n");
    assert_eq!(out("print all [1 2 3]"), "3\n");
    assert_eq!(out("f: has [q] [q: 2 * 3] print f"), "6\n");
    assert_eq!(out("g: func [a b] [a + b] aa: [1 2] print apply :g aa"), "3\n");
    assert_eq!(out("print to-hex 255"), "#FF\n");
    assert_eq!(out("print log-2 8"), "3.0\n");
    assert_eq!(out("print square-root 16"), "4.0\n");
    assert_eq!(out("print sine 90"), "1.0\n");
    assert_eq!(out("print sixth [1 2 3 4 5 6]"), "6\n");
    assert_eq!(out("print mold split-path %a/b/c.txt"), "[%a/b/ %c.txt]\n");
    assert_eq!(out("print suffix? %a/b.txt"), ".txt\n");
    assert_eq!(out("print within? 5x5 0x0 10x10"), "true\n");
    assert_eq!(out("print dirize %a/b"), "%a/b/\n");
    assert_eq!(out("print undirize %a/b/"), "%a/b\n");
    assert_eq!(out("print ajoin [\"a\" 1 \"b\"]"), "a1b\n");
    assert_eq!(out("print to-issue \"abc\""), "#abc\n");
    assert_eq!(out("print block? list-env"), "true\n");
}
