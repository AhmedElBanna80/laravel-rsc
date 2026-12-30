[
  (let_declaration)
  (field_expression)
  (call_expression)
  (assignment_expression)
] @indent

(_ "(" ")" @end) @indent
(_ "[" "]" @end) @indent
(_ "{" "}" @end) @indent
(_ "<" ">" @end) @indent
(_ "<" "/>" @end) @indent

(jsx_element
  (jsx_opening_element) @start
  (jsx_closing_element)? @end) @indent
