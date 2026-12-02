; The highlights of graphlang for tree-sitter, printed by `tree_sitter.graph` from the tables
; the parser reads. Do not edit it: run `cargo graph tree-sitter` (DESIGN_TYPES §8).
; A later pattern wins over an earlier one.
(name) @variable
(comment) @comment
(quoted) @string
(regex) @string.regexp
(template_start) @string
(template_text) @string
(template "\"" @string)
(escape) @string.escape
(spec) @string.special
(number) @number
(suffix) @type
(truth) @boolean
(nothing) @constant.builtin
(anything) @variable.builtin
(identity) @variable.builtin
(rust_path) @string.special
(statement left: (name) @variable)
(statement left: (quoted) @variable)
(entry left: (name) @property)
(entry left: (quoted) @property)
(field name: (name) @property)
(field name: (quoted) @property)
(field_name name: (name) @property)
(field_name name: (quoted) @property)
(shorthand (name) @property)
["match" "for" "include" "extern" "as" "fn"] @keyword
["and" "is" "or" "in" "not"] @keyword.operator
["!=" "%" "*" "+" "-" ".." "..=" "/" ":" "<" "<=" "==" ">" ">=" "??" "|" "." "^" "="] @operator
["(" ")" "[" "]" "{" "}"] @punctuation.bracket
[";" "," "=>"] @punctuation.delimiter
(hole "{" @punctuation.special "}" @punctuation.special)
