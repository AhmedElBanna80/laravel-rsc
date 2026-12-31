; What is between brackets.
(arguments ")" @end) @indent
(parameters ")" @end) @indent
(ordered_field_declaration_list ")" @end) @indent
(parenthesized_expression ")" @end) @indent
(tuple_expression ")" @end) @indent
(tuple_type ")" @end) @indent
(tuple_pattern ")" @end) @indent
(tuple_struct_pattern ")" @end) @indent
(array_expression "]" @end) @indent
(slice_pattern "]" @end) @indent
(attribute_item "]" @end) @indent
(block "}" @end) @indent
(match_block "}" @end) @indent
(jsx_expression "}" @end) @indent
(jsx_spread "}" @end) @indent
(declaration_list "}" @end) @indent
(field_declaration_list "}" @end) @indent
(enum_variant_list "}" @end) @indent
(field_initializer_list "}" @end) @indent
(use_list "}" @end) @indent
(struct_pattern "}" @end) @indent
(token_tree "(" ")" @end) @indent
(token_tree "[" "]" @end) @indent
(token_tree "{" "}" @end) @indent

; A tag over more than one line, and what is in it.
(jsx_opening_element ">" @end) @indent
(jsx_self_closing_element "/>" @end) @indent
(jsx_element . (jsx_opening_element) @start (jsx_closing_element) @end) @indent

; The rest of a statement on the next line.
[(let_declaration) (field_expression)] @indent
