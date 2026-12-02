// The tree-sitter grammar of graphlang, printed by `tree_sitter.graph` from the tables the
// parser reads (`operators`, `Lexeme`, `parse_reserved`). Do not edit it: change a table, or
// the printer, and run `cargo graph tree-sitter` (DESIGN_TYPES §8).
module.exports = grammar({
  name: 'graph',
  word: $ => $.name,
  extras: $ => [/\s+/, $.comment],
  reserved: {
    global: $ => ['match', 'for', 'in', 'is', 'and', 'or', 'not', 'include', 'extern', 'id', 'as', 'fn', 'never', '_', 'true', 'false'],
    any_word: $ => [],
  },
  rules: {
    source_file: $ => repeat(choice($.statement, $.inclusion, $.extern)),
    statement: $ => seq(field('left', choice($._rank_2, $._keyword_name)), ':', field('right', $._rank_1), ';'),
    inclusion: $ => seq('include', choice(field('file', $.quoted), seq('[', sep1(field('file', $.quoted)), ']')), optional(seq('as', field('name', $.name))), ';'),
    extern: $ => seq('extern', field('name', $.name), optional(seq(':', 'fn', '(', sep(field('input', $._rank_1)), ')', '=>', field('output', $._rank_1))), optional(seq('=', field('path', $.rust_path))), ';'),
    rust_path: $ => /[^;]+/,

    _rank_1: $ => choice($._rank_2, alias($._binary_1, $.binary)),
    _binary_1: $ => choice(
      seq(field('left', $._rank_1), field('operator', ':'), field('right', $._rank_2))),
    _rank_2: $ => choice($._rank_3, alias($._binary_2, $.binary)),
    _binary_2: $ => choice(
      seq(field('left', $._rank_2), field('operator', '|'), field('right', $._rank_3))),
    _rank_3: $ => choice($._rank_4, alias($._binary_3, $.binary)),
    _binary_3: $ => choice(
      seq(field('left', $._rank_3), field('operator', '??'), field('right', $._rank_4))),
    _rank_4: $ => choice($._rank_5, alias($._binary_4, $.binary)),
    _binary_4: $ => choice(
      seq(field('left', $._rank_4), field('operator', 'or'), field('right', $._rank_5))),
    _rank_5: $ => choice($._rank_6, alias($._binary_5, $.binary)),
    _binary_5: $ => choice(
      seq(field('left', $._rank_5), field('operator', 'and'), field('right', $._rank_6))),
    _rank_6: $ => choice($._rank_7, alias($._prefixed_6, $.prefixed)),
    _prefixed_6: $ => choice(
      seq(field('operator', 'not'), field('operand', $._rank_6))),
    _rank_7: $ => choice($._rank_8, alias($._binary_7, $.binary), alias($._prefixed_7, $.prefixed)),
    _binary_7: $ => choice(
      seq(field('left', $._rank_7), field('operator', '!='), field('right', $._rank_8)),
      seq(field('left', $._rank_7), field('operator', '<'), field('right', $._rank_8)),
      seq(field('left', $._rank_7), field('operator', '<='), field('right', $._rank_8)),
      seq(field('left', $._rank_7), field('operator', '=='), field('right', $._rank_8)),
      seq(field('left', $._rank_7), field('operator', '>'), field('right', $._rank_8)),
      seq(field('left', $._rank_7), field('operator', '>='), field('right', $._rank_8)),
      seq(field('left', $._rank_7), field('operator', 'is'), field('right', choice($._rank_8, alias($._prefixed_7, $.prefixed))))),
    _prefixed_7: $ => choice(
      seq(field('operator', '!='), field('operand', $._rank_8)),
      seq(field('operator', '<'), field('operand', $._rank_8)),
      seq(field('operator', '<='), field('operand', $._rank_8)),
      seq(field('operator', '=='), field('operand', $._rank_8)),
      seq(field('operator', '>'), field('operand', $._rank_8)),
      seq(field('operator', '>='), field('operand', $._rank_8)),
      seq(field('operator', 'in'), field('operand', $._rank_8))),
    _rank_8: $ => choice($._rank_9, alias($._binary_8, $.binary), alias($._postfixed_8, $.postfixed)),
    _binary_8: $ => choice(
      seq(field('left', $._rank_9), field('operator', '..'), field('right', $._rank_9)),
      seq(field('left', $._rank_9), field('operator', '..='), field('right', $._rank_9))),
    _postfixed_8: $ => choice(
      prec(1, seq(field('operand', $._rank_9), field('operator', '..')))),
    _rank_9: $ => choice($._rank_10, alias($._binary_9, $.binary), alias($._section_9, $.section)),
    _binary_9: $ => choice(
      seq(field('left', $._rank_9), field('operator', '+'), field('right', $._rank_10)),
      seq(field('left', $._rank_9), field('operator', '-'), field('right', $._rank_10))),
    _section_9: $ => choice(
      seq(field('operator', '+'), field('right', $._rank_10))),
    _rank_10: $ => choice($._rank_11, alias($._binary_10, $.binary), alias($._section_10, $.section)),
    _binary_10: $ => choice(
      seq(field('left', $._rank_10), field('operator', '%'), field('right', $._rank_11)),
      seq(field('left', $._rank_10), field('operator', '*'), field('right', $._rank_11)),
      seq(field('left', $._rank_10), field('operator', '/'), field('right', $._rank_11))),
    _section_10: $ => choice(
      seq(field('operator', '%'), field('right', $._rank_11)),
      seq(field('operator', '*'), field('right', $._rank_11)),
      seq(field('operator', '/'), field('right', $._rank_11))),
    _rank_11: $ => choice($._rank_12, alias($._prefixed_11, $.prefixed)),
    _prefixed_11: $ => choice(
      seq(field('operator', '-'), field('operand', $._rank_11))),
    _rank_12: $ => choice($._primary, alias($._field_12, $.field), alias($._index_12, $.index)),
    _field_12: $ => seq(field('base', $._rank_12), '.', field('name', choice(reserved('any_word', $.name), $.quoted))),
    _index_12: $ => seq(field('base', $._rank_12), '[', field('index', $._index), ']'),

    _index: $ => choice($._rank_1, $.slice_to),
    slice_to: $ => seq(choice('..', '..='), field('to', $._rank_9)),
    _primary: $ => choice($.numeral, $.quoted, alias($._escaped_quoted, $.quoted), $.regex, $.template, $.name,
      $.truth, $.anything, $.nothing, $.identity, $.outer, $.field_name, $.parenthesized, $.list, $.repeated,
      $.walk, $.braces, $.match),

    comment: $ => /\/\/[^\n]*/,
    name: $ => /[A-Za-z_][A-Za-z0-9_]*/,
    number: $ => /[0-9][0-9_]*(\.[0-9][0-9_]*)?/,
    quoted: $ => /"(\\(?s:.)|[^"\\])*"/,
    regex: $ => /r"[^"]*"|r#"([^"]|"+[^"#])*"+#|r##"([^"]|"+[^"#]|"+#[^"#])*"+##|r###"([^"]|"+[^"#]|"+#[^"#]|"+##[^"#])*"+###/,

    numeral: $ => seq(field('digits', $.number), optional(field('suffix', alias(token.immediate(/[A-Za-z_][A-Za-z0-9_]*/), $.suffix)))),
    _escaped_quoted: $ => /\\"([^"\\]|\\[^"])*\\"/,
    template: $ => seq(field('start', alias(/f"/, $.template_start)), repeat(choice($.template_text, $.escape, $.hole)),
      token.immediate('"')),
    template_text: $ => token.immediate(prec(1, /[^"\\{}]+/)),
    escape: $ => choice(token.immediate(prec(1, /\\(.|\n)/)), token.immediate('{{'), token.immediate('}}')),
    hole: $ => seq(token.immediate('{'), field('value', $._rank_2), optional(field('spec', $.spec)), '}'),
    spec: $ => token(prec(1, /:[^}]*/)),
    truth: $ => choice('true', 'false'),
    anything: $ => '_',
    nothing: $ => 'never',
    identity: $ => 'id',
    outer: $ => seq(repeat1('^'), field('name', $.name)),
    field_name: $ => seq('.', field('name', choice(reserved('any_word', $.name), $.quoted))),
    parenthesized: $ => seq('(', $._rank_1, ')'),
    list: $ => seq('[', optional(sep1(choice($._rank_1, $.spread))), ']'),
    spread: $ => seq('..', optional(field('of', $._rank_1))),
    repeated: $ => seq('[', sep1(choice($._rank_1, $.spread)), ';', field('count', $._rank_1), ']'),
    walk: $ => choice(
      seq('[', field('body', $._rank_1), 'for', sep1($.clause), ']'),
      seq('{', field('body', $.entry), 'for', sep1($.clause), '}')),
    clause: $ => seq(field('pattern', $._rank_1), 'in', field('list', $._rank_1)),
    braces: $ => seq('{', optional(sep1(choice($.entry, $.shorthand, $.copy))), '}'),
    entry: $ => seq(field('left', choice($._rank_2, $._keyword_name)), ':', field('right', $._rank_1)),
    _keyword_name: $ => choice(alias('match', $.name), alias('for', $.name), alias('in', $.name), alias('is', $.name), alias('and', $.name), alias('or', $.name), alias('not', $.name), alias('include', $.name), alias('extern', $.name), alias('as', $.name), alias('fn', $.name)),
    shorthand: $ => choice($.name, $.identity),
    copy: $ => seq('..', field('from', $._rank_1)),
    match: $ => seq('match', field('subject', $._rank_1), '{', sep1($.arm), '}'),
    arm: $ => seq(field('pattern', $._rank_1), '=>', field('result', $._rank_1)),
  },
});

function sep(rule) { return optional(sep1(rule)); }
function sep1(rule) { return seq(rule, repeat(seq(',', rule)), optional(',')); }
