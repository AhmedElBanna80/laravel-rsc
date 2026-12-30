; Where two of these fit, the last one counts.

; Rust

(identifier) @variable
(metavariable) @variable
[(field_identifier) (shorthand_field_identifier)] @property
[(type_identifier) (fragment_specifier)] @type
(primitive_type) @type.builtin
(self) @variable.special
(parameter pattern: (identifier) @variable.parameter)
(closure_parameters (identifier) @variable.parameter)

; By its first letter it is a type or a variant, and in capitals a constant.
((identifier) @type (#match? @type "^[A-Z]"))
((identifier) @constant (#match? @constant "^[A-Z][A-Z0-9_]+$"))

(function_item name: (identifier) @function)
(function_signature_item name: (identifier) @function)
; What is called: `f()`, `a::f()`, `a.f()`, each also with `::<T>`. `Some()` and `Role::Owner()` are not functions.
(call_expression function: (identifier) @function)
(call_expression function: (scoped_identifier name: (identifier) @function))
(call_expression function: (field_expression field: (field_identifier) @function.method))
(generic_function (identifier) @function)
(generic_function (scoped_identifier name: (identifier) @function))
(generic_function (field_expression field: (field_identifier) @function.method))
(call_expression function: [(identifier) @type (scoped_identifier name: (identifier) @type)] (#match? @type "^[A-Z]"))
(macro_invocation
  macro: [
    (identifier) @function.special
    (scoped_identifier name: (identifier) @function.special)
  ]
  "!" @function.special)
(macro_definition name: (identifier) @function.special)

["(" ")" "[" "]" "{" "}"] @punctuation.bracket
["." "," ";" "::"] @punctuation.delimiter
[
  "!=" "%" "%=" "&" "&=" "&&" "*" "*=" "+" "+=" "-" "-=" "->" ".." "..=" "..." "/=" ":" "<<" "<<=" "<" "<=" "="
  "==" "=>" ">" ">=" ">>" ">>=" "@" "^" "^=" "|" "|=" "||" "?"
] @operator
(unary_expression "!" @operator)
(type_arguments ["<" ">"] @punctuation.bracket)
(type_parameters ["<" ">"] @punctuation.bracket)
(bracketed_type ["<" ">"] @punctuation.bracket)

[
  "as" "async" "await" "break" "const" "continue" "default" "dyn" "else" "enum" "extern" "fn" "for" "if" "impl" "in"
  "let" "loop" "macro_rules!" "match" "mod" "move" "pub" "ref" "return" "static" "struct" "trait" "type" "union"
  "unsafe" "use" "where" "while" "yield"
  (crate) (super) (mutable_specifier)
] @keyword

[(string_literal) (raw_string_literal) (char_literal)] @string
(escape_sequence) @string.escape
[(integer_literal) (float_literal)] @number
(boolean_literal) @boolean
(lifetime "'" @lifetime (identifier) @lifetime)
(attribute_item) @attribute
(inner_attribute_item) @attribute
[(line_comment) (block_comment)] @comment
(line_comment (doc_comment)) @comment.doc
(block_comment (doc_comment)) @comment.doc

; Markup

(jsx_opening_element ["<" ">"] @punctuation.bracket)
(jsx_closing_element ["</" ">"] @punctuation.bracket)
(jsx_self_closing_element ["<" "/>"] @punctuation.bracket)
((jsx_identifier) @tag (#match? @tag "^[a-z]"))
((jsx_identifier) @type (#match? @type "^[A-Z]|[.]"))
(jsx_attribute_name) @attribute
(jsx_attribute "=" @operator)
(jsx_string) @string
(jsx_entity) @string.escape
