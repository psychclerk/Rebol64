REBOL [title: "Word frequency counter" version: 1.0]

text: "the quick brown fox jumps over the lazy dog the fox"
append text " "
words: parse/all text [some [copy w to " " skip]]
sort words

cur: none
cnt: 0
foreach w words [
    either w = cur [cnt: cnt + 1] [
        if cur [
            line: join cur " "
            print join line cnt
        ]
        cur: w
        cnt: 1
    ]
]
line: join cur " "
print join line cnt
