# Rebol64 — REBOL v2 compatible interpreter in Rust

A from-scratch, console-first reimplementation of the REBOL v2 language
(Core 2.7.x semantics), targeting 100% compatibility with the original
interpreter's datatypes, natives, mezzanine, evaluator semantics, and the
`parse` dialect. View/VID GUI support is planned as a later milestone via an
immediate-mode Rust GUI backend.

## Usage

```
rebol                 # interactive console (REPL)
rebol script.r        # run a script
rebol -c "print 1+2"  # evaluate a one-liner (like rebol --do)
rebol -q              # quiet (no banner)
```

## Architecture

```
source text -> reader (lexer+parser) -> Block tree -> evaluator -> Value
```

- `reader` — tokenizes and parses source into nested blocks (code is data)
- `value` — the full REBOL v2 datatype enum
- `format` — `mold`/`form` output rules per datatype
- `context` — objects and word binding
- `eval` — the evaluator: infix precedence, refinements, paths, do/reduce
- `natives` — the REBOL v2 native functions
- `mezz` — the mezzanine, written in REBOL itself and loaded at boot
- `parse` — the `parse` dialect engine
- `error` — the `error!` system

## Status

Milestone 1 (reader + mold/form) in progress. See the plan in PRs/issues.
