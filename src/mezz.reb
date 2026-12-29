sum: func [blk] [s: 0 foreach x blk [s: s + x] s]

empty?: func [s] [length? s = 0]

not-empty?: func [s] [not empty? s]

sign?: func [n] [either n < 0 [-1] [either n > 0 [1] [0]]]

map: func [f blk] [collect [foreach x blk [keep f x]]]

filter: func [f blk] [collect [foreach x blk [if f x [keep x]]]]

contains?: func [s v] [find s v <> none]

max-of: func [blk] [m: first blk foreach x blk [if x > m [m: x]] m]

min-of: func [blk] [m: first blk foreach x blk [if x < m [m: x]] m]
