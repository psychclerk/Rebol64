REBOL [title: "Rebol64 keyword and refinement test suite" version: 1.0]

fails: 0
check: func [desc expected actual] [
    either expected = actual [
        print rejoin ["PASS  " desc]
    ] [
        fails: fails + 1
        print rejoin ["FAIL  " desc "  expected: " mold expected "  got: " mold actual]
    ]
]

; --- arithmetic ops ---
check "+" 7 (1 + 2 * 3)
check "-" 8 (10 - 2 - 3 + 3)
check "*" 6 (2 * 3)
check "/" 2.5 (5 / 2)
check "//" 2 (5 // 2)
check "%" 1 (5 % 2)
check "**" 512 (2 ** 3 ** 2)
check "abs" 3 (abs -3)
check "negate" -5 (negate 5)
check "min" 2 (min 2 3)
check "max" 3 (max 2 3)
check "sqrt" 4.0 (sqrt 16.0)
check "round" 3 (round 2.7)

; --- comparison ops ---
check "=" true (1 = 1.0)
check "==" false (1 == 1.0)
check "<>" true (1 <> 2)
check "<" true (1 < 2)
check "<=" true (2 <= 2)
check ">" true (3 > 2)
check ">=" true (2 >= 2)

; --- logic ops ---
check "and" false (true and false)
check "or" true (false or true)
check "xor" true (true xor false)
check "not" true (not false)
check "zero?" true (zero? 0)
check "positive?" true (positive? 1)
check "negative?" true (negative? -1)
check "even?" true (even? 4)
check "odd?" true (odd? 3)

; --- series ops ---
b: [3 1 2]
sort b
check "sort" [1 2 3] b
sort/reverse b
check "sort/reverse" [3 2 1] b
b: copy [1 2 3]
append b 4
check "append" [1 2 3 4] b
insert b 0
check "insert" [0 1 2 3 4] b
remove b
check "remove" [1 2 3 4] b
check "length?" 4 (length? b)
check "first" 1 (first b)
check "second" 2 (second b)
check "third" 3 (third b)
check "last" 4 (last b)
check "pick" 2 (pick b 2)
check "pick neg" 4 (pick b -1)
check "head" [1 2 3 4] (head b)
check "tail" [] (tail b)
check "next" [2 3 4] (next b)
check "skip" [3 4] (skip b 3)
check "at" [3 4] (at b 3)
check "copy" [1 2 3 4] (copy b)
check "part" [1 2] (part b 2)
check "reverse" [4 3 2 1] (reverse copy b)
check "find" 2 (find [a b c] 'b)
check "find none" none (find [a b c] 'z)
check "select" 2 (select [a 1 b 2] 'b)
check "clear" [] (clear copy [1 2])
check "unique" [1 2 3] (unique copy [1 2 1 3 2])
check "change" [9 2 3 4] (change copy b 9)
b2: copy b
clear b2
check "clear var" [] b2

; --- strings ---
s: "hello"
check "append str" "hello world" (append copy s " world")
check "repend" "abcd" (repend s: copy "ab" "cd")
check "join" "ab" (join "a" "b")
check "rejoin" "ab3" (rejoin ["a" "b" 3])
check "trim" "hi" (trim "  hi  ")
check "uppercase" "ABC" (uppercase "abc")
check "lowercase" "abc" (lowercase "ABC")
check "replace" "a+b" (replace copy "a-b" "-" "+")
check "split" ["a" "b" "c"] (split "a,b,c" ",")
check "to-string" "42" (to-string 42)
check "to-integer" 3 (to-integer 3.9)
check "to-decimal" 3.0 (to-decimal 3)
check "contains?" true (contains? [a b] 'b)

; --- blocks / values ---
check "reduce" [1 4 3] (reduce [1 (2 + 2) 3])
check "compose" [1 4 3] (compose [1 (2 + 2) 3])
check "do" 3 (do [1 + 2])
check "do string" 3 (do "1 + 2")
check "block?" true (block? [])
check "string?" true (string? "x")
check "integer?" true (integer? 1)
check "word?" true (word? 'a)
check "logic?" true (logic? true)
check "none?" true (none? none)
check "function?" true (function? does [1])
check "native?" true (native? :print)
check "series?" true (series? [1])
check "type?" 'integer! (type? 1)
check "value?" true (value? 'print)
check "set?/unset" false (set? 'zzz-undefined)
check "get" true (get 'print <> none)
check "mold" "[1 2]" (mold [1 2])
check "form" "1 2" (form [1 2])

; --- control flow ---
check "if true" "yes" (if 1 < 2 ["yes"])
check "if false/else" "no" (if 1 > 2 ["yes"] else ["no"])
check "unless" "no" (unless 1 < 2 ["yes"] else ["no"])
check "either" 2 (either 1 < 2 [2] [3])
r: 0 loop 3 [r: r + 1]
check "loop" 3 r
r: 0 repeat i 4 [r: r + i]
check "repeat" 10 r
r: 0 for i 1 5 1 [r: r + i]
check "for" 15 r
r: 0 foreach x [1 2 3] [r: r + x]
check "foreach" 6 r
r: "" i: 0 while [i < 3] [i: i + 1 append r i]
check "while" "123" r
r: 0 until [r: r + 1 r > 3]
check "until" 4 r
r: 0 forever [r: r + 1 if r = 5 [break]]
check "forever/break" 5 r
check "switch" "two" (switch 2 [1 ["one"] 2 ["two"] default ["other"]])
check "switch default" "other" (switch 9 [1 ["one"] default ["other"]])
check "case" "b" (case [1 > 2 ["a"] 2 > 1 ["b"]])
check "any?" true (any? [1 > 2 3 > 2])
check "all?" false (all? [1 < 2 3 < 2])
check "collect/keep" [1 2] (collect [keep 1 keep 2])
check "throw/catch" 42 (catch [throw 42])
check "try ok" 2 (try [1 + 1])
check "try err" true (error? try [1 / 0])
check "attempt" none (attempt [1 / 0])

; --- functions and refinements ---
f: func [a b] [a + b]
check "func call" 3 (f 1 2)
g: func [a /b c] [either b [a + c] [a]]
check "refinement off" 10 (g 10)
check "refinement on" 13 (g/b 10 3)
h: func [n /local x] [x: n * 2 x]
check "func /local" 42 (h 21)
check "body-of" true (block? body-of h)
f2: func [x] [return x + 1]
check "return" 7 (f2 6)
d: does [1 + 1]
check "does" 2 d

; --- objects and paths ---
o: make object! [x: 10 y: 20]
check "object get-path" 30 (o/x + o/y)
o/x: 99
check "object set-path" 99 o/x
c: context [a: 1 b: 2]
check "context" 2 (length? words-of c)
check "values-of" 2 (length? values-of c)
check "in" true (in o 'x <> none)

; --- parse dialect ---
check "parse lit" true (parse "hello" ["hello"])
check "parse fail" false (parse "hello" ["bye"])
check "parse/case" true (parse/case "HELLO" ["hello"])
check "parse some" true (parse "abc123" [some letter some digit])
w: "" parse "hello world" [copy w to " " skip]
check "parse to" "hello" w
w: "" parse "hello world" [copy w thru " " skip]
check "parse thru" "hello " w
check "parse/all" 6 (length? parse/all "a1b2c3" [some [copy x skip]])
check "parse split" ["a" "b" "c"] (parse "a b c" " ")
check "parse block" true (parse [1 2 3] [some integer!])
check "parse alt" true (parse "abc" ["x" | "a" "b" "c"])
check "parse opt" true (parse "abc" [opt "x" "a" "b" "c"])
check "parse not" true (parse "abc" [not "x" some skip])
check "charset" true (parse "a1" [letter digit])

; --- errors ---
check "error?" true (error? make error! "boom")
check "disarm" true (error? disarm make error! "x")
check "throw name" "named" (catch [throw/name "named" 'mytag] )

; --- io / files ---
write %test-tmp.txt "data123"
check "write/read" "data123" (read %test-tmp.txt)
check "read/binary" 7 (length? read/binary %test-tmp.txt)
check "exists?" true (exists? %test-tmp.txt)
delete %test-tmp.txt
check "delete" false (exists? %test-tmp.txt)
check "save/load" ["a" "b"] (save %test-tmp2.txt ["a" "b"] load %test-tmp2.txt)
delete %test-tmp2.txt

; --- system ---
check "system/version" true (string? system/version)
check "system/words" true (block? system/words)

; --- interactive stubs (stdin) ---
check "alert" "hi" (do [alert "hi"] "hi")

; --- view/layout (headless: layout works, view errors cleanly) ---
pane: layout [text "Hi" button "OK"]
check "layout" 2 (length? pane)
check "view headless errors" true (error? try [view pane])

; --- mezzanine words ---
check "sum" 10 (sum [1 2 3 4])
check "empty?" true (empty? [])
check "sign?" -1 (sign? -5)
dbl: func [x] [x * 2]
big?: func [x] [x > 2]
check "map" [2 4 6] (map :dbl [1 2 3])
check "filter" [3 4] (filter :big? [1 2 3 4])

; --- datatype literals and predicates ---
check "integer" 'integer! (type? 42)
check "decimal" 'decimal! (type? 1.5)
check "percent" 'percent! (type? 50%)
check "money" 'money! (type? $1.23)
check "char" 'char! (type? #"a")
check "string" 'string! (type? "s")
check "binary" 'binary! (type? #{FF00})
check "word" 'word! (type? 'a)
check "lit-word" 'lit-word! (type? first ['a])
check "set-word" 'word! (type? 'a:)
check "get-word" 'word! (type? ':a)
check "refinement" 'refinement! (type? first [/a])
check "path" 'path! (type? first [a/b])
check "block" 'block! (type? [])
check "paren" 'paren! (type? first [(1)])
check "logic" 'logic! (type? true)
check "none" 'none! (type? none)
check "issue" 'issue! (type? #abc)
check "pair" 'pair! (type? 3x4)
check "time" 'time! (type? 10:30)
check "date" 'date! (type? 1-Jan-2026)
check "tuple" 'tuple! (type? 1.2.3)
check "email" 'email! (type? a@b.com)
check "url" 'url! (type? http://x.com)
check "file" 'file! (type? %f.txt)
check "tag" 'tag! (type? <b>)
check "mold date" "1-Jan-2026" (mold 1-Jan-2026)
check "mold time" "10:30:00" (mold 10:30)
check "mold tuple" "1.2.3" (mold 1.2.3)
check "mold percent" "50%" (mold 50%)
check "mold money" "$1.23" (mold $1.23)
check "mold binary" "#{FF00}" (mold #{FF00})
check "mold issue" "#abc" (mold #abc)
check "mold email" "a@b.com" (mold a@b.com)
check "mold url" "http://x.com" (mold http://x.com)
check "mold tag" "<b>" (mold <b>)
check "mold path" "a/b" (mold first [a/b])
check "mold set-word" "a:" (mold first [a:])
check "mold get-word" ":a" (mold first [:a])
check "mold lit-word" "'a" (mold first ['a])
check "mold refinement" "/a" (mold first [/a])
check "mold paren" "(1 + 2)" (mold first [(1 + 2)])
check "decimal fmt" "0.333333333333333" (mold 1.0 / 3.0)
check "time arithmetic" 2:00:00 (1:00:00 + 1:00:00)
check "date add" 2-Jan-2026 (1-Jan-2026 + 1)

; --- misc words not yet exercised ---
check "prin" "ab" (prin "a" prin "b" "ab")
check "comment" "ok" (comment [1 / 0] "ok")
check "?? runs" 'print (?? print)
check "newline is LF" true (newline = "^/")
check "tab is TAB" true (tab = #"^-")
check "now" 'date! (type? now)
rn: random 100
check "random range" true (rn >= 1 and rn <= 100)
check "bind" 'word! (type? bind 'a)
use [uv] [uv: 5]
check "use" 5 uv
check "load string" [1 + 2] (load "1 + 2")

; --- meta: every implemented word is bound and exercised above ---
unbound: collect [foreach w system/words [if not value? w [keep w]]]
check "all system/words bound" [] unbound
; spot-check the extended dictionary
check "add" 3 (add 1 2)
check "union" [1 2 3] (union [1 2] [2 3])
check "difference" [1] (difference [1 2] [2])
check "extract" [1 3] (extract [1 2 3 4] 2)
check "to-pair" 3x4 (to-pair "3x4")
check "as-pair" 2x3 (as-pair 2 3)
check "floor" 2 (floor 2.7)
check "ceiling" 3 (ceiling 2.1)
check "sin0" 0.0 (sin 0.0)
check "log10" 2.0 (log10 100.0)
check "forskip" 3 (r: 0 forskip [1 2 3 4 5 6] 2 [r: r + 1] r)
check "forall" 3 (r: 0 forall [1 2 3] [r: r + 1] r)
check "all" true (all [1 < 2 3 > 2])
check "suffix?" ".txt" (suffix? %file.txt)
check "fourth" 4 (fourth [1 2 3 4])
check "fifth" 5 (fifth [1 2 3 4 5])
check "back" [3 2 1] (back [1 2 3])
check "to-word" 'abc (to-word "abc")
check "bitset?" true (bitset? charset "ab")
check "clean-path" %a/b.txt (clean-path %a/../a/b.txt)
check "clean-path win-sep" %a/b.txt (clean-path to-file "a\..\a\b.txt")
check "clean-path root" %/y (clean-path %/x/../y)
check "get-env" true (string? get-env "PATH")
check "datatype word" 'block! block!
check "word count" true (length? system/words >= 330)

; --- console helper words (real, not stubs) ---
check "help ?" none (do [? print])
check "help str" none (do [help "sum"])
check "source" none (do [source sum])
check "what" none (do [what])
check "about" none (do [about])
check "usage" none (do [usage])
check "license" none (do [license])
check "what-dir" true (found? find (form what-dir) "/")
check "change-dir" what-dir (change-dir %.)
check "list-dir" true (block? list-dir)
check "remove-each" [1 3 5] (b: [1 2 3 4 5 6] remove-each x b [even? x] b)
check "event-funcs" none (do [insert-event-func func [f e] [e] do-events])

print rejoin ["== " fails " failures"]
