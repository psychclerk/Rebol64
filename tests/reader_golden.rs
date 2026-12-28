use rebol64::value::Value;
use rebol64::{format, reader};

fn roundtrip(src: &str) -> String {
    let vals = reader::load(src).expect("parse failed");
    format::mold(&Value::block(vals))
}

#[test]
fn words_and_ints() {
    assert_eq!(roundtrip("print 1 + 2"), "[print 1 + 2]");
    assert_eq!(roundtrip("-42"), "[-42]");
}

#[test]
fn word_kinds() {
    assert_eq!(roundtrip("a: :b 'c /d"), "[a: :b 'c /d]");
}

#[test]
fn paths() {
    assert_eq!(roundtrip("system/version"), "[system/version]");
    assert_eq!(roundtrip("blk/1"), "[blk/1]");
}

#[test]
fn strings_and_escapes() {
    assert_eq!(roundtrip("\"hello world\""), "[\"hello world\"]");
    assert_eq!(roundtrip("\"a^/b\""), "[\"a^/b\"]");
    assert_eq!(roundtrip("\"say ^\"hi^\"\""), "[\"say ^\"hi^\"\"]");
}

#[test]
fn nested_blocks_and_parens() {
    assert_eq!(roundtrip("[a [b c] (d e)]"), "[[a [b c] (d e)]]");
    assert_eq!(roundtrip("[]"), "[[]]");
}

#[test]
fn scalar_literals() {
    assert_eq!(roundtrip("true false none"), "[true false none]");
    assert_eq!(roundtrip("1.5 100.0"), "[1.5 100.0]");
    assert_eq!(roundtrip("50%"), "[50%]");
    assert_eq!(roundtrip("$1.23"), "[$1.23]");
    assert_eq!(roundtrip("#\"a\""), "[#\"a\"]");
    assert_eq!(roundtrip("100x200"), "[100x200]");
    assert_eq!(roundtrip("10:30"), "[10:30:00]");
    assert_eq!(roundtrip("1-Jan-2026"), "[1-Jan-2026]");
    assert_eq!(roundtrip("2026-01-02"), "[2-Jan-2026]");
    assert_eq!(roundtrip("#abc"), "[#abc]");
    assert_eq!(roundtrip("a@b.com"), "[a@b.com]");
    assert_eq!(roundtrip("http://example.com/x"), "[http://example.com/x]");
    assert_eq!(roundtrip("%dir/file.txt"), "[%dir/file.txt]");
    assert_eq!(roundtrip("<b>"), "[<b>]");
    assert_eq!(roundtrip("#{DEADBEEF}"), "[#{DEADBEEF}]");
}

#[test]
fn time_and_decimal_mold() {
    assert_eq!(roundtrip("0:00:30"), "[0:00:30]");
    assert_eq!(roundtrip("10:30"), "[10:30:00]");
    assert_eq!(roundtrip("1.0 / 3.0"), "[1.0 / 3.0]");
}

#[test]
fn decimal_precision_matches_rebol() {
    assert_eq!(roundtrip("0.1 + 0.2"), "[0.1 + 0.2]");
    assert_eq!(format::mold(&Value::Decimal(1.0 / 3.0)), "0.333333333333333");
    assert_eq!(format::mold(&Value::Decimal(100.0)), "100.0");
    assert_eq!(format::mold(&Value::Decimal(1.5)), "1.5");
}

#[test]
fn bare_slash_is_word() {
    assert_eq!(roundtrip("a / b"), "[a / b]");
}

#[test]
fn comments_ignored() {
    assert_eq!(roundtrip("a ; comment\nb"), "[a b]");
}

#[test]
fn errors() {
    assert!(reader::load("[a b").is_err());
    assert!(reader::load("\"unterminated").is_err());
    assert!(reader::load("]").is_err());
}
