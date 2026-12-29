# Library examples (from the rebol.org script library)

Console-friendly scripts copied from the rebol.org script library
(mirror: `r3n/rebol.org`), each verified to run without errors under
Rebol64 with simulated stdin input. They are mostly function libraries —
run them, then call their functions from the REPL, or `do` them:

```
rebol -q examples/library/leapyear.r
rebol -q -c "do %examples/library/binary-search.r"
```

Covered areas: string processing (`substring`, `rightstring`, `csv`,
`bro2text`-style), math (`black-scholes`, `linear-interp`, `simetrics`,
`ordnum`), algorithms (`binary-search`, `alphametics`, `insert-mru`),
games/engines (`nim-engine`, `text-list-cover-up`, `demo1`), dates
(`leapyear`, `form-date`, `time-in-digits`), files (`gunzip`,
`recursive-read`, `headfull`, `patches`), misc (`simple`, `run`,
`hello-mini`, `directions`, `ftpdemo`, `ean13`).

`tests/library_smoke.rs` runs every file here with piped stdin and a
timeout, asserting no script errors.
