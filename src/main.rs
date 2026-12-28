use std::env;
use std::io::{self, BufRead, Write};

fn print_banner() {
    println!("Rebol64 — REBOL v2 compatible interpreter (Rust) 0.1.0");
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut quiet = false;
    let mut code: Option<String> = None;
    let mut script: Option<String> = None;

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
            path => script = Some(path.to_string()),
        }
        i += 1;
    }

    if !quiet {
        print_banner();
    }

    if let Some(c) = code {
        println!("{c}");
        return;
    }

    if let Some(path) = script {
        match std::fs::read_to_string(&path) {
            Ok(src) => println!("{src}"),
            Err(e) => {
                eprintln!("Cannot read script {path}: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

    // REPL stub: echo until the evaluator lands in M1/M2.
    let stdin = io::stdin();
    loop {
        print!(">> ");
        let _ = io::stdout().flush();
        let mut line = String::new();
        match stdin.lock().read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                let t = line.trim();
                if t == "quit" || t == "halt" {
                    break;
                }
                if !t.is_empty() {
                    println!("{t}");
                }
            }
            Err(_) => break,
        }
    }
}
