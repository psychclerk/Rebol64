use rebol64::eval::{run, Eval};
use rebol64::value::Value;

#[test]
fn every_rebol2_dictionary_word_is_implemented() {
    let list = include_str!("data/rebol2_words_clean.txt");
    let words: Vec<&str> = list.lines().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    assert!(words.len() >= 330, "canonical list too small: {}", words.len());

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
        "missing {} of {} dictionary words: {}",
        missing.len(),
        words.len(),
        missing.join(" ")
    );

    let count = run("length? system/words", &mut ev).unwrap();
    if let Value::Integer(n) = count {
        assert!(n >= words.len() as i64, "system/words count {n} < list {}", words.len());
    }
}
