use rebol64::{eval, format};
use std::env;
use std::io::{self, BufRead, Write};

fn print_banner() {
    println!("Rebol64 — REBOL v2 compatible interpreter (Rust) 0.1.0");
}

fn run_source(src: &str, ev: &mut eval::Eval, echo: bool) {
    match eval::run(src, ev) {
        Ok(v) => {
            print!("{}", ev.out);
            ev.out.clear();
            if echo && !matches!(v, rebol64::value::Value::None | rebol64::value::Value::Unset) {
                println!("== {}", format::mold(&v));
            }
        }
        Err(e) => {
            print!("{}", ev.out);
            ev.out.clear();
            match e.kind {
                rebol64::error::ErrorKind::Throw(_) => eprintln!("** Throw: {}", e.message),
                rebol64::error::ErrorKind::Normal => {
                    eprintln!("** Script Error: {}", e.message)
                }
            }
        }
    }
    if let Some(code) = ev.halt_code {
        std::process::exit(code);
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut quiet = false;
    let mut code: Option<String> = None;
    let mut script: Option<String> = None;
    let mut script_args: Vec<String> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-q" | "--quiet" => quiet = true,
            "-c" | "--do" => {
                if i + 1 < args.len() {
                    code = Some(args[i + 1].clone());
                    i += 1;
                }
            }
            other if other.starts_with('-') => {
                eprintln!("Unknown option: {other}");
                std::process::exit(2);
            }
            path => {
                if script.is_none() {
                    script = Some(path.to_string());
                } else {
                    script_args.push(path.to_string());
                }
            }
        }
        i += 1;
    }

    if !quiet {
        print_banner();
    }

    let mut ev = eval::Eval::new();
    if !script_args.is_empty() {
        let args_block = rebol64::value::Value::block(
            script_args.iter().map(|a| rebol64::value::Value::string(a)).collect(),
        );
        if let Some(rebol64::value::Value::Object(sys)) = ev.global.get("system").cloned() {
            if let Some(rebol64::value::Value::Object(opts)) =
                sys.borrow().get("options").cloned()
            {
                opts.borrow_mut().insert("args".to_string(), args_block);
            }
        }
    }

    if let Some(c) = code {
        run_source(&c, &mut ev, false);
        return;
    }

    if let Some(path) = script {
        match std::fs::read_to_string(&path) {
            Ok(src) => run_source(&src, &mut ev, false),
            Err(e) => {
                eprintln!("Cannot read script {path}: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

    let stdin = io::stdin();
    let mut lock = stdin.lock();
    let mut buf = String::new();
    loop {
        print!(">> ");
        let _ = io::stdout().flush();
        buf.clear();
        match lock.read_line(&mut buf) {
            Ok(0) => break,
            Ok(_) => {
                let t = buf.trim();
                if t == "quit" || t == "halt" {
                    break;
                }
                if !t.is_empty() {
                    let mut src = t.to_string();
                    while !balanced(&src) {
                        print!("... ");
                        let _ = io::stdout().flush();
                        buf.clear();
                        match lock.read_line(&mut buf) {
                            Ok(0) => break,
                            Ok(_) => src.push('\n'),
                            Err(_) => break,
                        }
                        src.push_str(&buf);
                    }
                    run_source(&src, &mut ev, true);
                }
            }
            Err(_) => break,
        }
    }
}

fn balanced(src: &str) -> bool {
    let mut depth = 0i32;
    let mut in_str = false;
    let mut prev = '\0';
    for c in src.chars() {
        if in_str {
            if c == '"' && prev != '^' {
                in_str = false;
            }
        } else {
            match c {
                '"' => in_str = true,
                '[' | '(' => depth += 1,
                ']' | ')' => depth -= 1,
                _ => {}
            }
        }
        prev = c;
    }
    depth <= 0 && !in_str
}
