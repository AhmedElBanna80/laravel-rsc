[
  (string_literal)
  (raw_string_literal)
  (jsx_string)
] @string

[
  (line_comment)
  (block_comment)
] @comment.inclusive

(jsx_element) @element

[
  (jsx_opening_element)
  (jsx_closing_element)
  (jsx_self_closing_element)
  (jsx_expression)
] @default
