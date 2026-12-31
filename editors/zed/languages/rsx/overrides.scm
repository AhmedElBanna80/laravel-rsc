; Where config.toml has other rules: in a string and a comment, and between tags, where `//` is text.
(string_literal) @string
(raw_string_literal) @string
(jsx_string) @string
(line_comment) @comment.inclusive
(block_comment) @comment.inclusive

(jsx_element) @element
; Rust again.
(jsx_opening_element) @default
(jsx_self_closing_element) @default
(jsx_closing_element) @default
(jsx_expression) @default
