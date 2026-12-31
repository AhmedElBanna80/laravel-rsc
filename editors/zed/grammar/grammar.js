/**
 * @file The Rust of tree-sitter-rust 0.24.2 (`rust.js`, unchanged), with markup wherever an expression may be.
 * @license MIT
 */
/// <reference types="tree-sitter-cli/dsl" />
// After a change: `npm run grammar` in this folder's parent.

const rust = require('./rust.js');

/** After these an expression may start, as `rust` in crates/inertia-rsc-build/src/parse.rs has it. */
const BEFORE = [',', ';', '=', '=>', '==', '+=', '<=', '|', '||', '&', '&&', 'return', 'break'];

/** A macro has no expressions, only signs and words. Markup may be at its start, and after those of them. */
const withMarkup = (tokens, markup) =>
  choice(...[['(', ')'], ['[', ']'], ['{', '}']].map(([open, close]) => seq(open, optional(markup), repeat(choice(tokens, prec(1, seq(choice(...BEFORE), markup)))), close)));

module.exports = grammar(rust, {
  name: 'rsx',

  // The last one only tells the scanner that the parser is recovering from an error.
  externals: ($, all) => [...all.slice(0, -1), $._jsx_start, all.at(-1)],

  rules: {
    _expression_except_range: ($, rusts) => choice(rusts, $._jsx),
    token_tree: ($) => withMarkup($._tokens, $._jsx),
    delim_token_tree: ($) => withMarkup($._delim_tokens, $._jsx),

    _jsx: ($) => choice($.jsx_element, $.jsx_self_closing_element),
    jsx_element: ($) => seq($.jsx_opening_element, repeat($._jsx_child), $.jsx_closing_element),
    // Without a name it is a fragment.
    jsx_opening_element: ($) => seq(alias($._jsx_start, '<'), optional(seq(field('name', $.jsx_identifier), repeat($._jsx_attribute))), '>'),
    jsx_closing_element: ($) => seq('</', optional(field('name', $.jsx_identifier)), '>'),
    jsx_self_closing_element: ($) => seq(alias($._jsx_start, '<'), field('name', $.jsx_identifier), repeat($._jsx_attribute), '/>'),

    _jsx_child: ($) => choice($._jsx, $.jsx_expression, $.jsx_text, $.jsx_entity),
    jsx_text: () => choice(token(prec(1, /[^<{}&\s]([^<{}&]*[^<{}&\s])?/)), '&'),
    jsx_entity: () => token(prec(2, /&(#[0-9]+|#[xX][0-9a-fA-F]+|[A-Za-z][A-Za-z0-9]*);/)),
    // One expression, or none and only a comment.
    jsx_expression: ($) => seq('{', repeat($._statement), optional($._expression), '}'),

    _jsx_attribute: ($) => choice($.jsx_attribute, $.jsx_spread),
    jsx_attribute: ($) =>
      seq(field('name', alias($.jsx_identifier, $.jsx_attribute_name)), optional(seq('=', field('value', choice($.jsx_string, $.jsx_expression))))),
    jsx_spread: ($) => seq('{', '...', $._expression, '}'),
    jsx_string: ($) =>
      choice(
        seq('"', repeat(choice(alias(token.immediate(prec(1, /[^"&]+/)), $.jsx_string_text), $.jsx_entity, '&')), token.immediate('"')),
        seq("'", repeat(choice(alias(token.immediate(prec(1, /[^'&]+/)), $.jsx_string_text), $.jsx_entity, '&')), token.immediate("'")),
      ),
    jsx_identifier: () => /[\p{Alphabetic}_][\p{Alphabetic}\p{Nd}_.:-]*/,
  },
});
