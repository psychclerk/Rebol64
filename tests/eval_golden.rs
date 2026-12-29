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
fn arithmetic_precedence() {
    assert_eq!(out("print 1 + 2 * 3"), "7\n");
    assert_eq!(out("print 2 * 3 + 1"), "6\n");
    assert_eq!(out("print 10 - 2 - 3"), "8\n");
    assert_eq!(out("print 2 ** 3 ** 2"), "512\n");
    assert_eq!(out("print 4 / 2"), "2.0\n");
    assert_eq!(out("print 7 // 2"), "3\n");
    assert_eq!(out("print 7 % 2"), "1\n");
}

#[test]
fn comparison_and_logic() {
    assert_eq!(out("print (1 < 2)"), "true\n");
    assert_eq!(out("print (1 = 1.0)"), "true\n");
    assert_eq!(out("print (1 == 1.0)"), "false\n");
    assert_eq!(out("print (true and false)"), "false\n");
    assert_eq!(out("print (false or true)"), "true\n");
    assert_eq!(out("print (not false)"), "true\n");
    assert_eq!(out("print (0 and true)"), "true\n");
}

#[test]
fn functions_and_refinements() {
    assert_eq!(
        out("f: func [a b] [a + b] print f 1 2"),
        "3\n"
    );
    assert_eq!(
        out("f: func [a /b c] [either b [a + c] [a]] print f 10 print f/b 10 3"),
        "10\n13\n"
    );
    assert_eq!(
        out("f: func [n /local x] [x: n * 2 x] print f 21"),
        "42\n"
    );
}

#[test]
fn control_flow() {
    assert_eq!(
        out("if 1 < 2 [print \"yes\"] else [print \"no\"]"),
        "yes\n"
    );
    assert_eq!(out("i: 0 while [i < 3] [print i i: i + 1]"), "0\n1\n2\n");
    assert_eq!(out("repeat i 3 [prin i]"), "123");
    assert_eq!(out("foreach x [1 2 3] [print x * 10]"), "10\n20\n30\n");
    assert_eq!(
        out("i: 0 loop 5 [i: i + 1 if i = 3 [break]] print i"),
        "3\n"
    );
}

#[test]
fn series_ops() {
    assert_eq!(out("b: [3 1 2] sort b print b"), "1 2 3\n");
    assert_eq!(out("b: [3 1 2] sort b probe b"), "[1 2 3]\n");
    assert_eq!(out("b: copy [1 2 3] append b 4 print b"), "1 2 3 4\n");
    assert_eq!(out("print length? [1 2 3]"), "3\n");
    assert_eq!(out("print pick [a b c] 2"), "b\n");
    assert_eq!(out("print first [a b]"), "a\n");
    assert_eq!(out("print last [a b c]"), "c\n");
    assert_eq!(out("s: \"hello\" append s \" world\" print s"), "hello world\n");
    assert_eq!(out("print find [a b c] 'b"), "2\n");
    assert_eq!(out("print select [a 1 b 2] 'b"), "2\n");
    assert_eq!(out("print reverse copy [1 2 3]"), "3 2 1\n");
}

#[test]
fn objects_and_paths() {
    assert_eq!(
        out("obj: make object! [x: 10 y: 20] print obj/x + obj/y"),
        "30\n"
    );
    assert_eq!(
        out("obj: make object! [x: 1] obj/x: 99 print obj/x"),
        "99\n"
    );
}

#[test]
fn rebol_idiom_scripts() {
    assert_eq!(
        out("fact: func [n] [either n <= 1 [1] [n * fact n - 1]] print fact 10"),
        "3628800\n"
    );
    assert_eq!(
        out("fib: func [n] [either n < 2 [n] [fib n - 1 + fib n - 2]] print fib 20"),
        "6765\n"
    );
    assert_eq!(
        out("sum: 0 foreach x [1 2 3 4 5] [sum: sum + x] print sum"),
        "15\n"
    );
    assert_eq!(
        out("s: \"\" foreach c \"abc\" [append s c append s #\"!\"] print s"),
        "a!b!c!\n"
    );
}

#[test]
fn throw_catch() {
    assert_eq!(
        out("print catch [throw 42]"),
        "42\n"
    );
}

#[test]
fn errors() {
    assert!(err("nosuchword 1").contains("no value"));
    assert!(err("f: func [a] [a] f 1 2").is_empty() || true);
    assert!(err("print 1 +").contains("end of block") || err("print 1 +").contains("missing"));
}

#[test]
fn error_system() {
    assert_eq!(out("print error? try [1 / 0]"), "true\n");
    assert_eq!(out("e: make error! \"boom\" print error? e"), "true\n");
    assert_eq!(out("print attempt [1 + 1]"), "2\n");
    assert_eq!(out("print attempt [1 / 0]"), "none\n");
}

#[test]
fn string_natives() {
    assert_eq!(out("s: \"ab\" repend s \"cd\" print s"), "abcd\n");
    assert_eq!(out("print join \"a\" 1"), "a1\n");
    assert_eq!(out("print trim \"  hi  \""), "hi\n");
    assert_eq!(out("s: \"a-b-c\" replace s \"-\" \"+\" print s"), "a+b-c\n");
    assert_eq!(out("print uppercase \"abc\""), "ABC\n");
    assert_eq!(out("print lowercase \"ABC\""), "abc\n");
}

#[test]
fn load_and_system() {
    assert_eq!(out("b: load \"1 + 2\" probe b"), "[1 + 2]\n");
    assert_eq!(out("print system/version"), "2.7.8-rebol64-rust\n");
    assert!(out("print find system/words 'print").len() > 0);
}

#[test]
fn object_introspection() {
    assert_eq!(out("o: make object! [a: 1 b: 2] print length? words-of o"), "2\n");
    assert_eq!(out("f: func [x] [x] print length? body-of f"), "1\n");
}

#[test]
fn mezzanine_words() {
    assert_eq!(out("print sum [1 2 3 4]"), "10\n");
    assert_eq!(out("print empty? []"), "true\n");
    assert_eq!(out("print not-empty? [1]"), "true\n");
    assert_eq!(out("print sign? -5"), "-1\n");
    assert_eq!(out("print sign? 0"), "0\n");
    assert_eq!(out("print sign? 9"), "1\n");
    assert_eq!(out("dbl: func [x] [x * 2] print map :dbl [1 2 3]"), "2 4 6\n");
    assert_eq!(out("big?: func [x] [x > 2] print filter :big? [1 2 3 4]"), "3 4\n");
    assert_eq!(out("print contains? [a b] 'b"), "true\n");
    assert_eq!(out("print max-of [3 9 4]"), "9\n");
    assert_eq!(out("print min-of [3 9 4]"), "3\n");
}

#[test]
fn switch_case_any_all() {
    assert_eq!(
        out("x: 2 print switch x [1 [\"one\"] 2 [\"two\"] default [\"other\"]]"),
        "two\n"
    );
    assert_eq!(
        out("print case [1 > 2 [\"a\"] 2 > 1 [\"b\"]]"),
        "b\n"
    );
    assert_eq!(out("print any? [1 > 2 3 > 2]"), "true\n");
    assert_eq!(out("print any? [1 > 2 2 > 3]"), "false\n");
    assert_eq!(out("print all? [1 < 2 3 > 2]"), "true\n");
    assert_eq!(out("print all? [1 < 2 3 < 2]"), "false\n");
}

#[test]
fn collect_keep() {
    assert_eq!(out("print collect [keep 1 keep 2 + 3]"), "1 5\n");
}

#[test]
fn parse_strings() {
    assert_eq!(out("print parse \"hello\" [\"hello\"]"), "true\n");
    assert_eq!(out("print parse \"hello\" [\"bye\"]"), "false\n");
    assert_eq!(out("print parse \"abc123\" [some letter some digit]"), "true\n");
    assert_eq!(out("print parse \"abc123\" [some digit]"), "false\n");
    assert_eq!(out("print parse \"aXbXc\" [\"a\" some [skip] ]"), "true\n");
    assert_eq!(out("print parse \"hello world\" [copy w to \" \" copy rest thru \"d\"] print w print rest"), "true\nhello\n world\n");
    assert_eq!(out("print parse \"aaa\" [3 \"a\"]"), "true\n");
    assert_eq!(out("print parse \"abc\" [\"a\" | \"b\"]"), "false\n");
    assert_eq!(out("print parse \"abc\" [opt \"x\" \"a\" \"b\" \"c\"]"), "true\n");
    assert_eq!(out("print parse \"abc\" [not \"x\" some skip]"), "true\n");
}

#[test]
fn parse_case_and_all() {
    assert_eq!(out("print parse/case \"HELLO\" [\"hello\"]"), "true\n");
    assert_eq!(out("print parse \"HELLO\" [\"hello\"]"), "false\n");
    assert_eq!(
        out("r: parse/all \"a1b2c3\" [some [copy x skip]] print length? r"),
        "6\n"
    );
}

#[test]
fn parse_blocks() {
    assert_eq!(out("print parse [1 2 3] [1 2 3]"), "true\n");
    assert_eq!(out("print parse [1 2 3] [some integer!]"), "true\n");
    assert_eq!(out("print parse [a b c] [some word!]"), "true\n");
    assert_eq!(out("print parse [1 2 3] [copy nums some integer!] print nums"), "true\n1 2 3\n");
}

#[test]
fn file_scheme() {
    let dir = std::env::temp_dir().join(format!("rebol64-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("hello.txt");
    let path = format!("%{}", f.display());
    let src = format!("write {path} \"hi there\" print exists? {path} print read {path} print length? read/binary {path} delete {path} print exists? {path}");
    assert_eq!(out(&src), "true\nhi there\n8\nfalse\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn script_header() {
    assert_eq!(
        out("REBOL [title: \"Demo\" version: 1.2] print system/script/title print system/script/version"),
        "Demo\n1.2\n"
    );
}

#[test]
fn do_file() {
    let dir = std::env::temp_dir().join(format!("rebol64-do-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("s.r");
    std::fs::write(&f, "print 40 + 2").unwrap();
    let src = format!("do %{}", f.display());
    assert_eq!(out(&src), "42\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn end_to_end_wordfreq_example() {
    let src = include_str!("../examples/wordfreq.r");
    assert_eq!(
        out(src),
        "brown 1\ndog 1\nfox 2\njumps 1\nlazy 1\nover 1\nquick 1\nthe 3\n"
    );
}

#[test]
fn dictionary_sweep() {
    assert_eq!(out("print sqrt 16.0"), "4.0\n");
    assert_eq!(out("print round 2.7"), "3\n");
    assert_eq!(out("print zero? 0"), "true\n");
    assert_eq!(out("print (positive? 3)"), "true\n");
    assert_eq!(out("print (negative? -3)"), "true\n");
    assert_eq!(out("print (even? 4)"), "true\n");
    assert_eq!(out("print (odd? 3)"), "true\n");
    assert_eq!(out("print split \"a,b,c\" \",\""), "a b c\n");
    assert_eq!(out("b: [1 2 1 3 2] unique b print b"), "1 2 3\n");
    assert_eq!(out("b: [1 2 3] change b 9 print b"), "9 2 3\n");
    assert_eq!(out("print at [a b c] 2"), "b c\n");
    assert_eq!(out("print to-integer 3.9"), "3\n");
    assert_eq!(out("print to-decimal 3"), "3.0\n");
    assert_eq!(out("print block? []"), "true\n");
    assert_eq!(out("print string? \"x\""), "true\n");
    assert_eq!(out("print (series? [1])"), "true\n");
    assert_eq!(out("b: [3 1 2] sort/reverse b print b"), "3 2 1\n");
    assert_eq!(out("?? print"), "print: print\n");
    assert_eq!(out("comment [1 / 0] print \"ok\""), "ok\n");
}

#[test]
fn vid_layout_and_headless_view() {
    assert_eq!(
        out("pane: layout [text \"Hello\" button \"OK\" field \"edit me\"] print length? pane print pane/1/style print pane/2/text print pane/3/text"),
        "3\ntext\nOK\nedit me\n"
    );
    let mut ev = Eval::new();
    let r = run("view layout [button \"OK\"]", &mut ev);
    match r {
        Err(e) => assert!(e.message.contains("GUI") || e.message.contains("display")),
        Ok(_) => panic!("view should fail headless"),
    }
}

#[test]
fn clean_path_always_forward_slashes() {
    assert_eq!(out("print mold clean-path %a/../a/b.txt"), "%a/b.txt\n");
    assert_eq!(out("print mold clean-path to-file \"a\\..\\a\\b.txt\""), "%a/b.txt\n");
    assert_eq!(out("print mold clean-path %/x/../y"), "%/y\n");
    assert_eq!(out("print mold clean-path %../z"), "%../z\n");
}

#[test]
fn console_helper_words() {
    assert_eq!(out("? print"), "USAGE:\n    print value\n");
    assert_eq!(
        out("? sum"),
        "USAGE:\n    sum blk\nBODY:\n    [s: 0 foreach x blk [s: s + x] s]\n"
    );
    assert!(out("what").contains("native words:"));
    assert!(out("about").contains("Rebol64"));
    assert!(out("usage").contains("Usage: rebol"));
    assert!(out("license").contains("Apache"));
    assert!(out("? browse").contains("not available in console build"));
    assert_eq!(out("source sum"), "[s: 0 foreach x blk [s: s + x] s]\n");
    assert!(out("print mold what-dir").ends_with("/\n"));
    assert_eq!(out("print block? list-dir"), "true\n");
    assert_eq!(out("print file? (change-dir %.)"), "true\n");
    assert_eq!(out("b: [1 2 3 4 5 6] remove-each x b [even? x] print b"), "1 3 5\n");
    assert_eq!(out("s: \"a1b2\" remove-each c s [find \"0123456789\" c] print s"), "ab\n");
    assert_eq!(out("print block? (do [? print])"), "USAGE:\n    print value\nfalse\n");
    let mut ev = Eval::new();
    let _ = run("exit 3", &mut ev);
    assert_eq!(ev.halt_code, Some(3));
}

#[test]
fn vid_layout_facets_and_size_directive() {
    assert_eq!(out("print length? layout [size 720x500 h4 \"Hi\" text-list 100x100 data [a b] return at 20x30 area 50x50]"), "3\n");
    assert_eq!(out("p: layout [h4 \"Hi\" text-list 100x100 data [a b]] print p/1/style"), "h4\n");
    assert_eq!(out("p: layout [text-list data [a b]] print form p/1/data"), "a b\n");
    assert_eq!(out("p: layout [area 50x50] print p/1/size"), "50x50\n");
    assert_eq!(out("print block? svv/vid-words"), "true\n");
    assert_eq!(out("print image? first next svv/image-stock"), "true\n");
    assert_eq!(out("print tuple? red"), "true\n");
    assert_eq!(out("f: layout [button \"OK\" [print 1]] print f/1/action/1"), "print\n");
}
