; What is between brackets.
([(arguments) (parameters) (parenthesized_expression) (tuple_expression) (tuple_type) (tuple_pattern)] ")" @end) @indent
([(array_expression) (slice_pattern)] "]" @end) @indent
([
  (block) (match_block) (jsx_expression) (jsx_spread) (declaration_list) (field_declaration_list) (enum_variant_list)
  (field_initializer_list) (use_list) (struct_pattern)
] "}" @end) @indent
(token_tree [")" "]" "}"] @end) @indent

; A tag over more than one line, and what is in it.
(jsx_opening_element ">" @end) @indent
(jsx_self_closing_element "/>" @end) @indent
(jsx_element (jsx_closing_element) @end) @indent

; The rest of a statement on the next line.
[(let_declaration) (field_expression)] @indent
