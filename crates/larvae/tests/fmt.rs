/*!
These tests cover the formatter.

Most tests pair a source with its expected output, and this kind is easy to
read. A few tests assert properties over every sample at once. This kind finds
the failures that no person wrote a case for. The properties are: the output
must parse, a second format must change nothing, no line can end in
whitespace, and every comment must stay.
*/

use larvae::fmt::config::{
    CallParens, CallStyle, CollapseSimpleStatement, FunctionCall, FunctionDeclaration, IfExpansion,
    IfExpression, IfPlacement, IfStyle, IndentType, LineEndings, ListExpansion, PreferConst,
    PropertyOrder, QuoteStyle, SortTableTypes, SpaceAfterFunctionNames, TableTypes, TypeExpansion,
    TypeOperators, TypeSeparator, UnusedImports,
};
use larvae::fmt::{FmtConfig, format};

fn fmt(src: &str) -> String {
    format(src, &FmtConfig::default()).expect("formats")
}

fn fmt_with(src: &str, cfg: FmtConfig) -> String {
    format(src, &cfg).expect("formats")
}

fn narrow(width: usize) -> FmtConfig {
    FmtConfig {
        column_width: width,
        ..Default::default()
    }
}

/// This list holds each construct that must survive a round trip. The
/// property tests use it.
const SAMPLES: &[&str] = &[
    "local a = 1\n",
    "local a, b: number = 1, 2\n",
    "local t = { a = 1, [2] = 'x', 3 }\n",
    "local f = function(a, b) return a + b end\n",
    "function M.thing:method(a: number): string\n\treturn tostring(a)\nend\n",
    "if a then\n\tb()\nelseif c then\n\td()\nelse\n\te()\nend\n",
    "if local x: number? = f() then\n\tprint(x)\nelseif const y = g() then\n\tprint(y)\nend\n",
    "local y = if local x = f() then x elseif local z = g() then z else 0\n",
    "for i = 1, 10, 2 do\n\tprint(i)\nend\n",
    "for k, v in pairs(t) do\n\tprint(k, v)\nend\n",
    "while true do\n\tbreak\nend\n",
    "repeat\n\tx()\nuntil done\n",
    "do\n\tlocal scoped = 1\nend\n",
    "export type Thing = { a: number, b: string? }\n",
    "type Wide = {\n\tname: string,\n\thealth: number,\n\tposition: Vector3,\n\tinventory: { [string]: number },\n}\n",
    "local x = a and b or c\n",
    "local x = -y + #z\n",
    "local x = (a + b) * c\n",
    "local s = `interp {value} here`\n",
    "local s = [[\nlong\n]]\n",
    "-- leading\nlocal a = 1 -- trailing\n\n-- after a gap\nlocal b = 2\n",
    "--[[\n\ta long comment\n]]\nlocal a = 1\n",
    "local x = obj:method(1):chain(2).field\n",
    "return\n",
    "local x = value :: SomeType\n",
    "local x = if cond then a else b\n",
    "continue\n",
    "local f = require('@pkg/thing')\n",
    "do -- a note on the keyword\n\tx()\nend\n",
];

// --- properties ------------------------------------------------------------

#[test]
fn formatting_is_idempotent() {
    for src in SAMPLES {
        let once = fmt(src);
        let twice = fmt(&once);

        assert_eq!(once, twice, "unstable for {src:?}");
    }
}

/// The output must be in the same language as the input.
#[test]
fn output_always_parses() {
    for src in SAMPLES {
        let out = fmt(src);
        let lexed = larvae::syntax::lexer::lex(&out)
            .unwrap_or_else(|e| panic!("{src:?} produced unlexable output, {}", e.message));

        larvae::syntax::parser::parse(&out, &lexed.toks)
            .unwrap_or_else(|e| panic!("{src:?} produced unparsable output, {}", e.message));
    }
}

#[test]
fn no_output_line_ends_in_whitespace() {
    for src in SAMPLES {
        for line in fmt(src).lines() {
            assert_eq!(line, line.trim_end(), "trailing whitespace from {src:?}");
        }
    }
}

/*
A lost comment causes users to stop trusting a formatter. A case-by-case test
does not show this failure, because the output still looks correct.
*/
#[test]
fn every_comment_survives() {
    for src in SAMPLES {
        let out = fmt(src);
        let before = larvae::syntax::lexer::lex(src).expect("lexes");

        for (start, end) in &before.comments {
            let text = src[*start as usize..*end as usize].trim_end();

            assert!(out.contains(text), "{src:?} lost the comment {text:?}");
        }
    }
}

/// A file that is already in the target style must stay byte-identical.
#[test]
fn formatted_input_is_left_alone() {
    let already = "local Players = game:GetService(\"Players\")\n\nlocal function greet(name: string): string\n\treturn \"hi \" .. name\nend\n\nreturn greet\n";

    assert_eq!(fmt(already), already);
}

#[test]
fn an_empty_file_stays_empty() {
    assert_eq!(fmt(""), "\n");
    assert_eq!(fmt("\n\n\n"), "\n");
}

#[test]
fn a_file_that_does_not_parse_is_refused_rather_than_mangled() {
    assert!(format("local = = =", &FmtConfig::default()).is_err());
    assert!(format("local x = [[unterminated", &FmtConfig::default()).is_err());
}

// --- layout ----------------------------------------------------------------

#[test]
fn indentation_follows_nesting() {
    let out = fmt("if a then if b then c() end end");

    assert_eq!(out, "if a then\n\tif b then\n\t\tc()\n\tend\nend\n");
}

#[test]
fn a_call_that_does_not_fit_breaks_one_argument_per_line() {
    assert_eq!(
        fmt_with("f(alpha, beta, gamma)", narrow(16)),
        "f(\n\talpha,\n\tbeta,\n\tgamma\n)\n"
    );
}

/// This is the purpose of a group-based layout: an outer break is not an
/// inner break.
#[test]
fn an_inner_call_stays_on_one_line_when_the_outer_one_breaks() {
    let out = fmt_with("outer(inner(a), someVeryLongArgumentName)", narrow(30));

    assert!(
        out.contains("inner(a)"),
        "inner should not break, got {out}"
    );
    assert!(out.contains("outer(\n"), "outer should break, got {out}");
}

#[test]
fn a_long_binary_chain_breaks_with_the_operator_leading() {
    let out = fmt_with("local ok = first and second and third", narrow(24));

    assert_eq!(out, "local ok = first\n\tand second\n\tand third\n");
}

/// Operators with different precedences must not break at the same place.
#[test]
fn a_chain_breaks_at_the_loosest_operator_first() {
    let out = fmt_with("local x = aaaa and bbbb or cccc and dddd", narrow(24));

    assert!(out.contains("\n\tor "), "should break at or, got {out}");
    assert!(
        out.contains("aaaa and bbbb"),
        "and should stay flat, got {out}"
    );
}

#[test]
fn a_callback_hugs_the_parentheses_instead_of_indenting_twice() {
    let out = fmt("thing:Connect(function(a)\n\tprint(a)\nend)");

    assert_eq!(out, "thing:Connect(function(a)\n\tprint(a)\nend)\n");
}

#[test]
fn a_table_assigned_to_a_name_hangs_off_the_equals() {
    let out = fmt("local t = {\n\ta = 1,\n}");

    assert_eq!(out, "local t = {\n\ta = 1,\n}\n");
}

// --- what the author wrote -------------------------------------------------

#[test]
fn one_blank_line_is_kept_and_several_collapse_to_one() {
    assert_eq!(
        fmt("local a = 1\n\nlocal b = 2\n"),
        "local a = 1\n\nlocal b = 2\n"
    );
    assert_eq!(
        fmt("local a = 1\n\n\n\nlocal b = 2\n"),
        "local a = 1\n\nlocal b = 2\n"
    );
}

#[test]
fn a_newline_after_the_brace_keeps_a_table_expanded() {
    let out = fmt("local t = {\n\ta = 1\n}");

    assert_eq!(out, "local t = {\n\ta = 1,\n}\n");
}

#[test]
fn a_table_written_on_one_line_stays_on_one_line() {
    assert_eq!(fmt("local t = { a = 1 }"), "local t = { a = 1 }\n");
}

/*
This is the magic trailing comma. An author's comma after the last argument is
a request to stay expanded. This prevents a reflow of the call each time an
argument name changes.
*/
#[test]
fn a_trailing_comma_keeps_a_one_line_table_expanded() {
    assert_eq!(fmt("local t = { a, b, }"), "local t = {\n\ta,\n\tb,\n}\n");
}

#[test]
fn without_the_trailing_comma_the_same_table_stays_flat() {
    assert_eq!(fmt("local t = { a, b }"), "local t = { a, b }\n");
}

#[test]
fn magic_trailing_comma_can_be_turned_off() {
    let cfg = FmtConfig {
        magic_trailing_comma: false,
        ..Default::default()
    };

    assert_eq!(fmt_with("local t = { a, b, }", cfg), "local t = { a, b }\n");
}

/// Luau rejects a trailing comma in a call, so the width is the only layout
/// input for a call.
#[test]
fn a_call_is_laid_out_by_width_alone() {
    assert_eq!(fmt("f(\n\ta,\n\tb\n)"), "f(a, b)\n");
    assert!(format("f(a, b,)", &FmtConfig::default()).is_err());
}

#[test]
fn a_stray_semicolon_is_dropped() {
    assert_eq!(
        fmt("local a = 1;\n;\nlocal b = 2\n"),
        "local a = 1\nlocal b = 2\n"
    );
}

// --- comments --------------------------------------------------------------

#[test]
fn a_trailing_comment_stays_on_its_line() {
    assert_eq!(fmt("local a = 1   -- why\n"), "local a = 1 -- why\n");
}

#[test]
fn a_leading_comment_keeps_its_own_line_and_its_gap() {
    let out = fmt("local a = 1\n\n-- section\nlocal b = 2\n");

    assert_eq!(out, "local a = 1\n\n-- section\nlocal b = 2\n");
}

/*
A comment is a paragraph of its own, and the gap below one is the author's.

The formatter used to give a leading comment a plain line break below it, so
`-- note` and the code below it became one paragraph, whatever the author
wrote. The gap above the comment survived, which made the loss look like a
rule about comments and code rather than a defect.
*/
#[test]
fn a_gap_below_a_comment_is_kept() {
    assert_eq!(
        fmt("local a = 1\n-- section\n\nlocal b = 2\n"),
        "local a = 1\n-- section\n\nlocal b = 2\n"
    );
}

#[test]
fn no_gap_below_a_comment_stays_no_gap() {
    assert_eq!(
        fmt("local a = 1\n-- attached\nlocal b = 2\n"),
        "local a = 1\n-- attached\nlocal b = 2\n"
    );
}

#[test]
fn a_gap_between_two_comments_is_kept() {
    assert_eq!(
        fmt("-- one\n\n-- two\nlocal a = 1\n"),
        "-- one\n\n-- two\nlocal a = 1\n"
    );
}

/// A directive belongs to the file, and the gap below it separates it from the code
#[test]
fn a_gap_below_a_directive_is_kept() {
    assert_eq!(
        fmt("--!strict\n\nlocal a = 1\n"),
        "--!strict\n\nlocal a = 1\n"
    );
}

#[test]
fn a_gap_below_a_comment_is_kept_inside_a_block() {
    assert_eq!(
        fmt("if x then\n\t-- why\n\n\tfoo()\nend\n"),
        "if x then\n\t-- why\n\n\tfoo()\nend\n"
    );
}

/// Two comments close a block, and the gap between them is the author's too
#[test]
fn a_gap_between_two_comments_that_close_a_block_is_kept() {
    assert_eq!(
        fmt("do\n\tx()\n\t-- one\n\n\t-- two\nend\n"),
        "do\n\tx()\n\t-- one\n\n\t-- two\nend\n"
    );
}

/// One blank line is the separator. More than one says nothing more.
#[test]
fn several_gaps_below_a_comment_become_one() {
    assert_eq!(
        fmt("local a = 1\n-- note\n\n\n\nlocal b = 2\n"),
        "local a = 1\n-- note\n\nlocal b = 2\n"
    );
}

#[test]
fn a_comment_on_the_opening_keyword_is_not_lost() {
    assert_eq!(fmt("do -- note\n\tx()\nend"), "do -- note\n\tx()\nend\n");
}

#[test]
fn a_comment_at_the_end_of_a_block_is_kept() {
    assert_eq!(
        fmt("do\n\tx()\n\t-- last\nend"),
        "do\n\tx()\n\t-- last\nend\n"
    );
}

#[test]
fn a_comment_at_the_end_of_the_file_is_kept() {
    assert_eq!(
        fmt("local a = 1\n-- the end\n"),
        "local a = 1\n-- the end\n"
    );
}

/// A long comment's own lines are its content and must not be re-indented
#[test]
fn a_long_comment_keeps_its_interior_exactly() {
    let src = "do\n\t--[[\nnot indented\n\t]]\n\tx()\nend";

    assert!(fmt(src).contains("\nnot indented\n"));
}

#[test]
fn a_shebang_style_directive_survives() {
    assert!(fmt("--!strict\nlocal a = 1\n").starts_with("--!strict\n"));
}

// --- strings ---------------------------------------------------------------

#[test]
fn quotes_normalise_to_double_by_default() {
    assert_eq!(fmt("local s = 'hi'"), "local s = \"hi\"\n");
}

/// A quote change is not a simple swap. The escapes must change with the
/// quotes.
#[test]
fn requoting_fixes_the_escapes() {
    assert_eq!(fmt(r#"local s = 'it\'s'"#), "local s = \"it's\"\n");
    assert_eq!(
        fmt_with(
            r#"local s = "say \"hi\"""#,
            FmtConfig {
                quote_style: QuoteStyle::ForceSingle,
                ..Default::default()
            }
        ),
        "local s = 'say \"hi\"'\n"
    );
}

#[test]
fn the_quote_needing_fewer_escapes_wins() {
    // A double quote inside means single quotes need no escapes, so the
    // formatter keeps them.
    assert_eq!(fmt(r#"local s = 'say "hi"'"#), "local s = 'say \"hi\"'\n");
}

#[test]
fn preserve_leaves_every_literal_alone() {
    let cfg = FmtConfig {
        quote_style: QuoteStyle::Preserve,
        ..Default::default()
    };

    assert_eq!(fmt_with("local s = 'hi'", cfg), "local s = 'hi'\n");
}

#[test]
fn a_long_string_is_never_requoted() {
    assert_eq!(
        fmt("local s = [[it's \"both\"]]"),
        "local s = [[it's \"both\"]]\n"
    );
}

#[test]
fn escape_sequences_are_left_intact() {
    assert_eq!(
        fmt(r#"local s = "a\tb\nc\\d""#),
        "local s = \"a\\tb\\nc\\\\d\"\n"
    );
}

// --- options ---------------------------------------------------------------

#[test]
fn spaces_can_replace_tabs() {
    let cfg = FmtConfig {
        indent_type: IndentType::Spaces,
        indent_width: 2,
        ..Default::default()
    };

    assert_eq!(fmt_with("do\nx()\nend", cfg), "do\n  x()\nend\n");
}

#[test]
fn windows_line_endings_apply_everywhere() {
    let cfg = FmtConfig {
        line_endings: LineEndings::Windows,
        ..Default::default()
    };

    assert_eq!(fmt_with("do\nx()\nend", cfg), "do\r\n\tx()\r\nend\r\n");
}

/// The user asked for this option by name: a space before the parentheses.
#[test]
fn space_after_function_names_targets_definitions_and_calls_separately() {
    let defs = FmtConfig {
        space_after_function_names: SpaceAfterFunctionNames::Definitions,
        ..Default::default()
    };

    assert_eq!(
        fmt_with("local function f(a) return a end", defs),
        "local function f (a)\n\treturn a\nend\n"
    );

    let calls = FmtConfig {
        space_after_function_names: SpaceAfterFunctionNames::Calls,
        ..Default::default()
    };

    assert_eq!(fmt_with("print(1)", calls), "print (1)\n");
}

#[test]
fn inner_spacing_is_configurable() {
    let cfg = FmtConfig {
        space_inside_parens: true,
        space_inside_brackets: true,
        space_inside_braces: false,
        ..Default::default()
    };

    assert_eq!(fmt_with("f(a)", cfg.clone()), "f( a )\n");
    assert_eq!(
        fmt_with("local x = t[k]", cfg.clone()),
        "local x = t[ k ]\n"
    );
    assert_eq!(fmt_with("local t = { a }", cfg), "local t = {a}\n");
}

#[test]
fn call_parentheses_can_be_dropped_for_a_single_string_or_table() {
    let no_string = FmtConfig {
        call_parentheses: CallParens::NoSingleString,
        ..Default::default()
    };

    assert_eq!(fmt_with(r#"require("x")"#, no_string), "require \"x\"\n");

    let no_table = FmtConfig {
        call_parentheses: CallParens::NoSingleTable,
        ..Default::default()
    };

    assert_eq!(fmt_with("f({ a = 1 })", no_table), "f { a = 1 }\n");
}

#[test]
fn call_parentheses_are_added_by_default() {
    assert_eq!(fmt("require 'x'"), "require(\"x\")\n");
    assert_eq!(fmt("f { a = 1 }"), "f({ a = 1 })\n");
}

#[test]
fn collapse_simple_statement_folds_a_one_line_body() {
    let cfg = FmtConfig {
        collapse_simple_statement: CollapseSimpleStatement::Always,
        ..Default::default()
    };

    assert_eq!(
        fmt_with("local function f(a)\n\treturn a\nend", cfg.clone()),
        "local function f(a) return a end\n"
    );

    assert_eq!(
        fmt_with("if a then\n\treturn\nend", cfg),
        "if a then return end\n"
    );
}

fn preserve() -> FmtConfig {
    FmtConfig {
        collapse_simple_statement: CollapseSimpleStatement::Preserve,
        ..Default::default()
    }
}

/// Issue 46: `preserve` keeps each simple statement in the shape it was written.
#[test]
fn preserve_keeps_the_shape_the_author_wrote() {
    for src in [
        "if a then return end\n",
        "if a then\n\treturn\nend\n",
        "local function f(a) return a end\n",
        "local function f(a)\n\treturn a\nend\n",
        "local f = function() return 1 end\n",
        "local f = function()\n\treturn 1\nend\n",
    ] {
        assert_eq!(fmt_with(src, preserve()), src);
    }
}

/// A one-line statement that does not fit the column opens as usual.
#[test]
fn preserve_opens_a_one_line_statement_past_the_column() {
    assert_eq!(
        fmt_with(
            "if alpha then return beta end",
            FmtConfig {
                column_width: 20,
                ..preserve()
            }
        ),
        "if alpha then\n\treturn beta\nend\n"
    );
}

/*
A hugged call keeps its shape under `preserve`, past the column too.

This is stylua issue 1175: its `Input` mode measured an opened callback
as one line, and the call around it opened. Here `hug-last` reads the
kind of the last argument and no width, so the body cannot move the call.
*/
#[test]
fn preserve_keeps_a_hugged_call_hugged() {
    let cfg = FmtConfig {
        function_call: FunctionCall {
            style: CallStyle::HugLast,
            ..Default::default()
        },
        ..preserve()
    };

    let long = "a".repeat(100);

    for src in [
        format!("foo(1, function()\n\treturn {long} == b\nend)\n"),
        "foo(1, function() return 1 end)\n".to_string(),
    ] {
        assert_eq!(fmt_with(&src, cfg.clone()), src);
    }
}

#[test]
fn collapsing_never_swallows_a_comment() {
    let cfg = FmtConfig {
        collapse_simple_statement: CollapseSimpleStatement::Always,
        ..Default::default()
    };

    let out = fmt_with("local function f(a)\n\t-- why\n\treturn a\nend", cfg);

    assert!(out.contains("-- why"), "comment lost, got {out}");
    assert!(out.contains('\n'), "should not have collapsed, got {out}");
}

#[test]
fn collapse_is_off_by_default() {
    assert_eq!(
        fmt("local function f(a) return a end"),
        "local function f(a)\n\treturn a\nend\n"
    );
}

fn collapse(mode: CollapseSimpleStatement) -> FmtConfig {
    FmtConfig {
        collapse_simple_statement: mode,
        ..Default::default()
    }
}

fn empty(mode: CollapseSimpleStatement) -> FmtConfig {
    FmtConfig {
        collapse_empty_block: mode,
        ..Default::default()
    }
}

/*
`collapse_empty_block` decides the empty bodies, with the values of
`collapse_simple_statement`. A body with a comment stays open in every mode.
*/
#[test]
fn collapse_empty_block_decides_the_empty_bodies() {
    let open = "local f = function()\nend\nif x then\nend\nlocal g = function()\n\t-- todo\nend\n";
    let one_line =
        "local f = function() end\nif x then end\nlocal g = function()\n\t-- todo\nend\n";

    let cases = [
        (CollapseSimpleStatement::Never, open),
        (
            CollapseSimpleStatement::FunctionOnly,
            "local f = function() end\nif x then\nend\nlocal g = function()\n\t-- todo\nend\n",
        ),
        (
            CollapseSimpleStatement::ConditionalOnly,
            "local f = function()\nend\nif x then end\nlocal g = function()\n\t-- todo\nend\n",
        ),
        (CollapseSimpleStatement::Always, one_line),
    ];

    for (mode, want) in cases {
        assert_eq!(fmt_with(open, empty(mode)), want, "{mode:?}");
    }

    let preserve = empty(CollapseSimpleStatement::Preserve);

    assert_eq!(fmt_with(open, preserve.clone()), open);
    assert_eq!(fmt_with(one_line, preserve), one_line);

    // `function-only` is the default, and `collapse_simple_statement` does not reach an empty body.
    assert_eq!(
        fmt_with(open, collapse(CollapseSimpleStatement::Never)),
        cases[1].1
    );
    assert_eq!(
        fmt_with(
            one_line,
            FmtConfig {
                collapse_simple_statement: CollapseSimpleStatement::Always,
                ..empty(CollapseSimpleStatement::Never)
            }
        ),
        open
    );
}

/// A function that holds a function opens, and the inner one keeps its line. An `if` does not.
#[test]
fn a_function_that_holds_a_function_opens_around_it() {
    let cfg = collapse(CollapseSimpleStatement::Always);

    assert_eq!(
        fmt_with(
            "local function f() return function() return 1 end end\n",
            cfg.clone()
        ),
        "local function f()\n\treturn function() return 1 end\nend\n"
    );

    // The search reaches calls, tables, operators and `if` expressions.
    for src in [
        "local function f() g(function() end) end\n",
        "local function f() local x = { a = function() end } end\n",
        "local function f() return a and function() end end\n",
        "local function f() return if c then function() end else nil end\n",
    ] {
        let out = fmt_with(src, cfg.clone());

        assert!(out.lines().count() > 1, "{src:?} collapsed to {out:?}");
    }

    let guard = "if x then g(function() end) end\n";

    assert_eq!(fmt_with(guard, cfg), guard);
}

/// A stray `;` and a removed require print nothing, so a body of them is empty.
#[test]
fn a_body_of_what_the_formatter_drops_collapses_at_once() {
    let always = collapse(CollapseSimpleStatement::Always);

    assert_eq!(
        fmt_with("local function f() ; end\n", always.clone()),
        "local function f() end\n"
    );

    assert_eq!(
        fmt_with("local function f()\n\treturn 1;\nend\n", always.clone()),
        "local function f() return 1 end\n"
    );

    let remove = FmtConfig {
        unused_imports: UnusedImports::Remove,
        ..always
    };

    assert_eq!(
        fmt_with(
            "local function f()\n\tlocal Signal = require(\"@pkg/signal\")\nend\n",
            remove
        ),
        "local function f() end\n"
    );
}

/// A blank line holds a body open only where `block_newline_gaps` keeps it.
#[test]
fn a_blank_line_holds_a_body_open_only_where_it_survives() {
    let src = "local function f()\n\n\treturn 1\nend\n";

    assert_eq!(
        fmt_with(src, collapse(CollapseSimpleStatement::Always)),
        "local function f() return 1 end\n"
    );

    let kept = FmtConfig {
        collapse_simple_statement: CollapseSimpleStatement::Always,
        ..gaps(larvae::fmt::config::BlockNewlineGaps::Preserve)
    };

    assert_eq!(fmt_with(src, kept), src);
}

/// `preserve` reads the whole construct, so a header over several lines keeps the body open.
#[test]
fn preserve_reads_the_whole_construct() {
    let cfg = preserve();

    assert_eq!(
        fmt_with(
            "local function lerp(\n\ta: number,\n\tb: number\n): number return a + b end\n",
            cfg.clone()
        ),
        "local function lerp(a: number, b: number): number\n\treturn a + b\nend\n"
    );

    assert_eq!(
        fmt_with("if not character\n\tor not humanoid then return end\n", cfg),
        "if not character or not humanoid then\n\treturn\nend\n"
    );
}

/// Sources that exercise every path through a collapsible body.
const COLLAPSE_SOURCES: &[&str] = &[
    "if not ok then return end\n",
    "if not ok then\n\treturn\nend\n",
    "local function f(a) return a end\n",
    "local function f(a)\n\treturn a\nend\n",
    "local f = function() end\n",
    "local f = function()\nend\n",
    "if x then end\n",
    "if x then\nend\n",
    "signal:Connect(function() end)\n",
    "signal:Connect(function()\n\tfire()\nend)\n",
    "pcall(function()\n\treturn aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa == bbb\nend, 5)\n",
    "pcall(function() end, 5)\n",
    "task.defer(someLongArgumentName, anotherLongArgumentName, function() return x end)\n",
    "local function lerp(\n\ta: number,\n\tb: number\n): number return a + b end\n",
    "if not character\n\tor not humanoid then return end\n",
    "local function f()\n\n\treturn 1\nend\n",
    "local function f()\n\treturn 1;\nend\n",
    "local function f() ; end\n",
    "local function f()\n\n\nend\n",
    "local function f()\n\tlocal Signal = require(\"@pkg/signal\")\nend\n",
    "local t = { run = function() return 1 end, stop = function()\nend }\n",
    "local function outer() return function() return 1 end end\n",
    "if a then return function()\n\treturn 1\nend end\n",
    "local function f(a) --[[ why ]] return a end\n",
    "local function f() g(function() end) end\n",
    "if x then g(function() end) end\n",
    "for _, v in t do if v then break end end\n",
];

const COLLAPSE_MODES: [CollapseSimpleStatement; 5] = [
    CollapseSimpleStatement::Never,
    CollapseSimpleStatement::FunctionOnly,
    CollapseSimpleStatement::ConditionalOnly,
    CollapseSimpleStatement::Always,
    CollapseSimpleStatement::Preserve,
];

/// The configs a collapse meets: the call layouts, the block gaps, a removal, a narrow line.
fn collapse_bases() -> Vec<FmtConfig> {
    vec![
        FmtConfig::default(),
        calls(ListExpansion::WhenNeeded, CallStyle::HugLast),
        calls(ListExpansion::Always, CallStyle::OnePerLine),
        gaps(larvae::fmt::config::BlockNewlineGaps::Preserve),
        FmtConfig {
            unused_imports: UnusedImports::Remove,
            ..Default::default()
        },
        narrow(40),
    ]
}

#[test]
fn every_collapse_mode_is_idempotent_and_parses() {
    for src in COLLAPSE_SOURCES.iter().chain(SAMPLES) {
        for base in collapse_bases() {
            for (mode, empty) in COLLAPSE_MODES
                .iter()
                .flat_map(|m| COLLAPSE_MODES.iter().map(move |e| (*m, *e)))
            {
                let cfg = FmtConfig {
                    collapse_simple_statement: mode,
                    collapse_empty_block: empty,
                    ..base.clone()
                };

                let once = fmt_with(src, cfg.clone());
                let twice = fmt_with(&once, cfg);

                assert_eq!(
                    once, twice,
                    "unstable under {mode:?}, {empty:?} for {src:?}"
                );

                let lexed = larvae::syntax::lexer::lex(&once)
                    .unwrap_or_else(|e| panic!("{src:?} gave unlexable output, {}", e.message));

                larvae::syntax::parser::parse(&once, &lexed.toks)
                    .unwrap_or_else(|e| panic!("{src:?} gave unparsable output, {}", e.message));

                for line in once.lines() {
                    assert_eq!(line, line.trim_end(), "trailing whitespace from {src:?}");
                }
            }
        }
    }
}

/*
The output of `never` has every body open, and the output of `always` has
every body that fits collapsed, so `preserve` keeps both as they are.
*/
#[test]
fn preserve_changes_nothing_in_the_output_of_never_or_always() {
    for src in COLLAPSE_SOURCES.iter().chain(SAMPLES) {
        for base in collapse_bases() {
            let with = |mode| FmtConfig {
                collapse_simple_statement: mode,
                collapse_empty_block: mode,
                ..base.clone()
            };

            for end in [
                CollapseSimpleStatement::Never,
                CollapseSimpleStatement::Always,
            ] {
                let out = fmt_with(src, with(end));

                assert_eq!(
                    fmt_with(&out, with(CollapseSimpleStatement::Preserve)),
                    out,
                    "preserve moved the {end:?} output of {src:?}"
                );
            }
        }
    }
}

// --- types -----------------------------------------------------------------

#[test]
fn a_type_annotation_is_normalised_but_not_restructured() {
    assert_eq!(
        fmt("local x:   Array < string >  = {}"),
        "local x: Array<string> = {}\n"
    );

    assert_eq!(
        fmt("local f: (  number,string )->boolean"),
        "local f: (number, string) -> boolean\n"
    );
    assert_eq!(
        fmt("local t: {x:number,y:number}"),
        "local t: { x: number, y: number }\n"
    );
    assert_eq!(fmt("local u: A|B&C"), "local u: A | B & C\n");
    assert_eq!(fmt("local o: string ?"), "local o: string?\n");
    assert_eq!(
        fmt("local m: {[string] : number}"),
        "local m: { [string]: number }\n"
    );
}

#[test]
fn a_type_alias_keeps_its_shape() {
    let src = "export type Handler<T> = (T) -> ()\n";

    assert_eq!(fmt(src), src);
}

#[test]
fn generics_and_return_types_come_through() {
    let src = "local function map<T, U>(t: { T }, f: (T) -> U): { U }\n\treturn t\nend\n";

    assert_eq!(fmt(src), src);
}

/// This is the turbofish syntax. The parser needed a fix to accept it.
#[test]
fn explicit_type_instantiation_survives() {
    assert_eq!(
        fmt("local a = charm.atom<<number>>()"),
        "local a = charm.atom<<number>>()\n"
    );
    assert_eq!(
        fmt("local a = charm.atom<<(number, string)>>()"),
        "local a = charm.atom<<(number, string)>>()\n"
    );
}

#[test]
fn attributes_stay_above_their_function() {
    let src = "@native\nlocal function hot()\n\treturn 1\nend\n";

    assert_eq!(fmt(src), src);
}

// --- sort_requires ---------------------------------------------------------

use larvae::fmt::config::{RequireGrouping, SortRequires};

fn sorting(grouping: RequireGrouping) -> FmtConfig {
    FmtConfig {
        sort_requires: SortRequires {
            enabled: true,
            grouping,
        },
        ..Default::default()
    }
}

#[test]
fn requires_are_left_alone_unless_asked() {
    let src = "local b = require(\"b\")\nlocal a = require(\"a\")\n";

    assert_eq!(fmt(src), src);
}

#[test]
fn a_run_of_requires_sorts() {
    let out = fmt_with(
        "local c = require(\"c\")\nlocal a = require(\"a\")\nlocal b = require(\"b\")\n",
        sorting(RequireGrouping::Flat),
    );

    assert_eq!(
        out,
        "local a = require(\"a\")\nlocal b = require(\"b\")\nlocal c = require(\"c\")\n"
    );
}

/// The sort must never move a require past code that is not a require.
#[test]
fn a_statement_between_two_requires_breaks_the_run() {
    let src = "local c = require(\"c\")\nsideEffect()\nlocal a = require(\"a\")\n";

    assert_eq!(fmt_with(src, sorting(RequireGrouping::Flat)), src);
}

/// A blank line shows that the author groups the requires. The sort keeps
/// that decision.
#[test]
fn a_blank_line_separates_two_runs_that_sort_independently() {
    let out = fmt_with(
        "local d = require(\"d\")\nlocal c = require(\"c\")\n\nlocal b = require(\"b\")\nlocal a = require(\"a\")\n",
        sorting(RequireGrouping::Flat),
    );

    assert_eq!(
        out,
        "local c = require(\"c\")\nlocal d = require(\"d\")\n\nlocal a = require(\"a\")\nlocal b = require(\"b\")\n"
    );
}

/// This test shows why the emitter cannot write statements directly from the
/// list.
#[test]
fn a_comment_moves_with_the_require_it_describes() {
    let out = fmt_with(
        "-- about c\nlocal c = require(\"c\")\n-- about a\nlocal a = require(\"a\")\n",
        sorting(RequireGrouping::Flat),
    );

    assert_eq!(
        out,
        "-- about a\nlocal a = require(\"a\")\n-- about c\nlocal c = require(\"c\")\n"
    );
}

#[test]
fn a_trailing_comment_moves_with_its_require_too() {
    let out = fmt_with(
        "local c = require(\"c\") -- see c\nlocal a = require(\"a\") -- see a\n",
        sorting(RequireGrouping::Flat),
    );

    assert_eq!(
        out,
        "local a = require(\"a\") -- see a\nlocal c = require(\"c\") -- see c\n"
    );
}

#[test]
fn by_kind_groups_aliases_then_absolute_then_relative() {
    let out = fmt_with(
        "local r = require(\"./sibling\")\nlocal g = require(\"game/Thing\")\nlocal p = require(\"@pkg/signal\")\n",
        sorting(RequireGrouping::ByKind),
    );

    assert_eq!(
        out,
        "local p = require(\"@pkg/signal\")\n\nlocal g = require(\"game/Thing\")\n\nlocal r = require(\"./sibling\")\n"
    );
}

/// A computed require has no order that is safe to change.
#[test]
fn a_computed_require_is_not_sorted_and_breaks_the_run() {
    let src =
        "local c = require(\"c\")\nlocal x = require(base .. name)\nlocal a = require(\"a\")\n";

    assert_eq!(fmt_with(src, sorting(RequireGrouping::Flat)), src);
}

#[test]
fn sorting_is_idempotent_and_keeps_every_comment() {
    let src = "-- c\nlocal c = require(\"c\") -- t\nlocal a = require(\"a\")\n\nlocal b = require(\"@x/b\")\n";
    let cfg = sorting(RequireGrouping::ByKind);
    let once = fmt_with(src, cfg.clone());
    let twice = fmt_with(&once, cfg);

    assert_eq!(once, twice, "unstable");

    for text in ["-- c", "-- t"] {
        assert!(once.contains(text), "lost {text}, got {once}");
    }
}

/// A sort can move a comment above one it followed, where the comment check falls back.
#[test]
fn a_sort_that_reorders_comments_keeps_every_one() {
    let src = "-- about b\nlocal b = require(\"b\")\n-- about a\nlocal a = require(\"a\")\n";

    assert_eq!(
        fmt_with(src, sorting(RequireGrouping::Flat)),
        "-- about a\nlocal a = require(\"a\")\n-- about b\nlocal b = require(\"b\")\n"
    );
}

// --- regressions found by review -------------------------------------------

/// Two adjacent minus signs make a line comment.
#[test]
fn nested_unary_minus_keeps_its_space() {
    assert_eq!(fmt("local y = - -x"), "local y = - -x\n");
    assert_eq!(fmt("local y = -  -  -a"), "local y = - - -a\n");
    assert_eq!(
        fmt("local y = -x"),
        "local y = -x\n",
        "one minus still hugs"
    );
}

/// A statement that starts with `(` continues the line above as a call.
#[test]
fn a_dropped_semicolon_is_put_back_where_it_is_load_bearing() {
    assert_eq!(fmt("local a = b\n;(c)()\n"), "local a = b;\n(c)()\n");
    assert_eq!(fmt("local x = a;\n(f)()\n"), "local x = a;\n(f)()\n");
}

/// A `[` directly before a `[[ ]]` string opens a long string instead.
#[test]
fn a_bracket_index_of_a_long_string_keeps_its_space() {
    assert_eq!(fmt("local x = t[ [[k]] ]"), "local x = t[ [[k]] ]\n");
    assert_eq!(
        fmt("local u = { [ [[key]] ] = 1 }"),
        "local u = { [ [[key]] ] = 1 }\n"
    );
    assert_eq!(fmt("local x = t[ [=[k]=] ]"), "local x = t[ [=[k]=] ]\n");
}

#[test]
fn const_function_stays_const() {
    assert_eq!(fmt("const function f() end"), "const function f() end\n");
    assert_eq!(fmt("local function f() end"), "local function f() end\n");
}

/// A type can hold an expression through typeof. There, the tokens in `and 1`
/// must keep their space.
#[test]
fn a_word_and_a_number_in_a_type_keep_their_space() {
    assert_eq!(
        fmt("local v: typeof(x and 1) = nil"),
        "local v: typeof(x and 1) = nil\n"
    );
    assert_eq!(
        fmt("local w: typeof(2 or b) = nil"),
        "local w: typeof(2 or b) = nil\n"
    );
    assert_eq!(fmt("type T = typeof(1 .. 2)"), "type T = typeof(1 .. 2)\n");
}

/// A type function body is arbitrary Luau code, and a token replay damages it.
#[test]
fn a_type_function_body_is_emitted_as_written() {
    let src = "type function K(t)\n\tlocal a = 1\n\treturn t\nend\n";

    assert_eq!(fmt(src), src);
}

/// A `--!` directive has file scope, and it works only above every statement.
#[test]
fn sorting_requires_leaves_the_strict_directive_at_the_top() {
    let out = fmt_with(
        "--!strict\nlocal zzz = require(\"./z\")\nlocal aaa = require(\"./a\")\nreturn nil\n",
        sorting(RequireGrouping::Flat),
    );

    assert_eq!(
        out, "--!strict\nlocal aaa = require(\"./a\")\nlocal zzz = require(\"./z\")\nreturn nil\n",
        "the directive stays put and the requires still sort"
    );
}

// --- comments inside a statement -------------------------------------------

#[test]
fn a_comment_above_a_table_field_is_kept() {
    let src = "local t = {\n\t-- describes a\n\ta = 1,\n}\n";

    assert_eq!(fmt(src), src);
}

#[test]
fn a_comment_after_a_table_field_is_kept() {
    let src = "local t = {\n\ta = 1, -- one\n\tb = 2, -- two\n}\n";

    assert_eq!(fmt(src), src);
}

/// A table that holds only a comment is not the same as an empty table.
#[test]
fn a_table_of_only_a_comment_keeps_it() {
    let src = "local t = {\n\t-- nothing yet\n}\n";

    assert_eq!(fmt(src), src);
    assert_eq!(fmt("local t = {}"), "local t = {}\n");
}

/// A line comment kept on one line inside braces would comment out the
/// closing brace.
#[test]
fn a_comment_forces_a_table_to_expand() {
    assert_eq!(
        fmt("local t = { a = 1, -- one\n}"),
        "local t = {\n\ta = 1, -- one\n}\n"
    );
}

#[test]
fn table_comments_survive_a_second_pass() {
    let src = "local t = {\n\t-- a\n\ta = 1, -- t\n\t-- b\n\tb = 2,\n}\n";

    assert_eq!(fmt(&fmt(src)), fmt(src));
    assert_eq!(fmt(src), src);
}

#[test]
fn a_comment_inside_a_type_is_kept() {
    let src = "local function f(\n\toriginalError: (Error & { extensions: any? }) -- new syntax\n): GError?\n\treturn nil\nend\n";

    assert!(fmt(src).contains("-- new syntax"));
}

#[test]
fn a_comment_inside_a_parameter_list_is_kept() {
    let src = "local function x(...--[[comment here]])\nend\n";

    assert!(fmt(src).contains("--[[comment here]]"));
}

#[test]
fn a_comment_among_call_arguments_is_kept() {
    let src = "f(\n\t-- why\n\tx\n)\n";

    assert_eq!(fmt(src), src);
}

#[test]
fn a_comment_after_a_call_argument_is_kept() {
    let src = "g(\n\ta, -- first\n\tb -- second\n)\n";

    assert_eq!(fmt(src), src);
}

/// A commented call finds its `(` from its first argument, or from the `)` of an empty list.
#[test]
fn a_comment_in_an_empty_call_or_beside_a_callback_is_kept() {
    for src in [
        "f( -- nothing yet\n)\n",
        "connect(\n\t-- why\n\tfunction()\n\t\tfire()\n\tend\n)\n",
        "connect(\n\tsignal, -- the event\n\tfunction()\n\t\tfire()\n\tend\n)\n",
    ] {
        assert_eq!(fmt(src), src);
    }
}

#[test]
fn call_argument_comments_survive_a_second_pass() {
    let src = "f(\n\t-- why\n\tx\n)\n";

    assert_eq!(fmt(&fmt(src)), fmt(src));
}

/// The formatter lays out a call with no comments by width, exactly as before.
#[test]
fn placing_argument_comments_does_not_change_a_call_without_any() {
    assert_eq!(fmt("f(\n\ta,\n\tb\n)\n"), "f(a, b)\n");
}

/*
This is the backstop. It makes a lost comment impossible, not only unlikely.
`larvae fmt` writes to disk. Thus, when the emitter cannot place a comment,
larvae refuses the file and does not drop the comment without a message. Each
position that the backstop catches is one the emitter must learn.

The test asserts this over every construct in SAMPLES with a comment added to
it. Thus, when a future emitter change stops placement of a comment, the test
fails, and no user loses a comment.
*/
#[test]
fn a_comment_is_placed_or_the_file_is_refused_never_dropped() {
    let with_comments = [
        "local a = 1 -- trailing\n",
        "-- leading\nlocal a = 1\n",
        "do -- on the keyword\n\tx()\nend\n",
        "do\n\tx()\n\t-- last\nend\n",
        "local t = {\n\t-- field\n\ta = 1,\n}\n",
        "f(\n\t-- argument\n\tx\n)\n",
        "local function g(a --[[ param ]])\nend\n",
        "local x: number -- annotated\n",
        "--[[\n\tlong\n]]\nlocal a = 1\n",
    ];

    for src in with_comments {
        let before = larvae::syntax::lexer::lex(src).expect("lexes");

        match format(src, &FmtConfig::default()) {
            Ok(out) => {
                for (start, end) in &before.comments {
                    let text = src[*start as usize..*end as usize].trim_end();

                    assert!(out.contains(text), "{src:?} silently lost {text:?}");
                }
            }

            // A refusal is the acceptable outcome. A drop is not.
            Err(e) => assert!(
                format!("{e:#}").contains("would drop the comment"),
                "{src:?} failed for an unrelated reason, {e:#}"
            ),
        }
    }
}

// --- block_newline_gaps ----------------------------------------------------

fn gaps(mode: larvae::fmt::config::BlockNewlineGaps) -> FmtConfig {
    FmtConfig {
        block_newline_gaps: mode,
        ..Default::default()
    }
}

/// This is the default, and stylua does the same.
#[test]
fn a_blank_at_the_edge_of_a_block_is_dropped_by_default() {
    let src = "local function f()\n\n\tbody()\n\nend\n";

    assert_eq!(fmt(src), "local function f()\n\tbody()\nend\n");
}

#[test]
fn preserve_keeps_the_blank_at_both_edges() {
    let src = "local function f()\n\n\tbody()\n\nend\n";

    assert_eq!(
        fmt_with(src, gaps(larvae::fmt::config::BlockNewlineGaps::Preserve)),
        src
    );
}

#[test]
fn preserve_keeps_one_edge_when_only_one_has_a_blank() {
    let cfg = gaps(larvae::fmt::config::BlockNewlineGaps::Preserve);

    assert_eq!(
        fmt_with("do\n\n\tx()\nend\n", cfg.clone()),
        "do\n\n\tx()\nend\n"
    );
    assert_eq!(fmt_with("do\n\tx()\n\nend\n", cfg), "do\n\tx()\n\nend\n");
}

/// Blank lines between statements separate ideas, so the formatter keeps them
/// in each mode.
#[test]
fn a_blank_between_statements_is_not_an_edge_gap() {
    let src = "do\n\ta()\n\n\tb()\nend\n";

    assert_eq!(fmt(src), src, "kept even at the default");
}

#[test]
fn preserving_gaps_is_still_idempotent() {
    let cfg = gaps(larvae::fmt::config::BlockNewlineGaps::Preserve);
    let src = "local function f()\n\n\tif a then\n\n\t\tb()\n\n\tend\n\nend\n";
    let once = fmt_with(src, cfg.clone());

    assert_eq!(fmt_with(&once, cfg), once);
}

// --- table_newline_gaps ----------------------------------------------------

fn table_gaps(mode: larvae::fmt::config::TableNewlineGaps) -> FmtConfig {
    FmtConfig {
        table_newline_gaps: mode,
        ..Default::default()
    }
}

/*
The default keeps the groups the author wrote. A long table is written in
groups and the blank line is what marks one, so closing them turns the table
into one run of lines and loses the grouping.
*/
#[test]
fn a_blank_between_two_fields_survives_by_default() {
    let src = "local t = {\n\ta = 1,\n\n\tb = 2,\n}\nreturn t\n";

    assert_eq!(fmt(src), src);
}

/// More than one blank says nothing more than one does, as in a block.
#[test]
fn several_blanks_between_fields_become_one() {
    assert_eq!(
        fmt("local t = {\n\ta = 1,\n\n\n\n\tb = 2,\n}\nreturn t\n"),
        "local t = {\n\ta = 1,\n\n\tb = 2,\n}\nreturn t\n"
    );
}

/*
The gap above the first field sits between the `{` and the table, so it says
nothing about the fields and it closes. The one below the last field reads the
same way.
*/
#[test]
fn the_gaps_at_the_edges_of_a_table_close() {
    assert_eq!(
        fmt("local t = {\n\n\ta = 1,\n\tb = 2,\n\n}\nreturn t\n"),
        "local t = {\n\ta = 1,\n\tb = 2,\n}\nreturn t\n"
    );
}

/// The gap is the separator and not an addition to it, so a comment keeps its field.
#[test]
fn a_gap_above_a_comment_stays_above_the_comment() {
    let src = "local t = {\n\ta = 1,\n\n\t-- the second group\n\tb = 2,\n}\nreturn t\n";

    assert_eq!(fmt(src), src);
}

/// A table type reads its gaps the same way.
#[test]
fn a_table_type_keeps_its_gaps_too() {
    let src = "type Config = {\n\tfirstFieldNameHere: string,\n\tsecondFieldNameHere: number,\n\n\tthirdFieldNameHere: boolean,\n\tfourthFieldName: string,\n}\nreturn nil\n";

    assert_eq!(fmt(src), src);
}

/*
A sorted table type keeps none of them. The fields move out of the order the
gaps describe, so a kept gap would group what the author never grouped.
*/
#[test]
fn a_sorted_table_type_drops_its_gaps() {
    let cfg = FmtConfig {
        sort_table_types: larvae::fmt::config::SortTableTypes {
            order: larvae::fmt::config::PropertyOrder::Ascending,
            ..Default::default()
        },
        ..Default::default()
    };

    let out = fmt_with(
        "type Config = {\n\tlongestFieldNameHere: string,\n\n\tmid: number,\n\tab: boolean,\n}\nreturn nil\n",
        cfg,
    );

    assert!(!out.contains("\n\n"), "{out}");
}

/// `never` is the layout larvae had before the option.
#[test]
fn never_closes_every_gap_inside_a_table() {
    let cfg = table_gaps(larvae::fmt::config::TableNewlineGaps::Never);

    assert_eq!(
        fmt_with(
            "local t = {\n\ta = 1,\n\n\tb = 2,\n}\nreturn t\n",
            cfg.clone()
        ),
        "local t = {\n\ta = 1,\n\tb = 2,\n}\nreturn t\n"
    );
    assert_eq!(
        fmt_with(
            "type C = {\n\tfirstFieldNameHere: string,\n\tsecondFieldNameHere: number,\n\n\tthirdFieldNameHere: boolean,\n\tfourthFieldName: string,\n}\nreturn nil\n",
            cfg
        ),
        "type C = {\n\tfirstFieldNameHere: string,\n\tsecondFieldNameHere: number,\n\tthirdFieldNameHere: boolean,\n\tfourthFieldName: string,\n}\nreturn nil\n"
    );
}

#[test]
fn a_kept_table_gap_is_idempotent() {
    let src = "local t = {\n\ta = 1,\n\n\t-- second\n\tb = 2,\n\n\tc = 3,\n}\nreturn t\n";
    let once = fmt(src);

    assert_eq!(fmt(&once), once, "the second run moved something");
}

// --- require_binding -------------------------------------------------------

fn binding(mode: larvae::fmt::config::RequireBinding) -> FmtConfig {
    FmtConfig {
        require_binding: mode,
        ..Default::default()
    }
}

#[test]
fn require_binding_preserves_what_was_written_by_default() {
    let src = "local A = require(\"@pkg/a\")\nconst B = require(\"@pkg/b\")\nreturn A, B\n";

    assert_eq!(fmt(src), src);
}

#[test]
fn const_converts_a_local_require() {
    assert_eq!(
        fmt_with(
            "local Signal = require(\"@pkg/signal\")\nreturn Signal\n",
            binding(larvae::fmt::config::RequireBinding::Const)
        ),
        "const Signal = require(\"@pkg/signal\")\nreturn Signal\n"
    );
}

#[test]
fn local_converts_a_const_require_back() {
    assert_eq!(
        fmt_with(
            "const Signal = require(\"@pkg/signal\")\nreturn Signal\n",
            binding(larvae::fmt::config::RequireBinding::Local)
        ),
        "local Signal = require(\"@pkg/signal\")\nreturn Signal\n"
    );
}

/*
This case would turn a working file into a syntax error. Luau enforces const:
`Variable 'M' is constant and may not be reassigned`.
*/
#[test]
fn a_require_whose_name_is_reassigned_keeps_local() {
    let src = "local M = require(\"@pkg/m\")\nM = fallback\nreturn M\n";

    assert_eq!(
        fmt_with(src, binding(larvae::fmt::config::RequireBinding::Const)),
        src
    );
}

#[test]
fn only_a_single_unannotated_binding_converts() {
    let cfg = binding(larvae::fmt::config::RequireBinding::Const);

    for src in [
        "local A, B = require(\"@pkg/a\"), require(\"@pkg/b\")\nreturn A, B\n",
        "local S: Signal = require(\"@pkg/signal\")\nreturn S\n",
        "local x = compute()\nreturn x\n",
    ] {
        assert_eq!(fmt_with(src, cfg.clone()), src, "{src:?}");
    }
}

/// A require inside a function body is still a require
#[test]
fn a_nested_require_converts_too() {
    let out = fmt_with(
        "local function f()\n\tlocal S = require(\"@pkg/s\")\n\treturn S\nend\nreturn f\n",
        binding(larvae::fmt::config::RequireBinding::Const),
    );

    assert!(out.contains("const S = require"), "{out}");
}

#[test]
fn converting_the_binding_is_idempotent() {
    let cfg = binding(larvae::fmt::config::RequireBinding::Const);
    let once = fmt_with("local S = require(\"@pkg/s\")\nreturn S\n", cfg.clone());

    assert_eq!(fmt_with(&once, cfg), once);
}

// --- semicolons ------------------------------------------------------------

fn semis(mode: larvae::fmt::config::Semicolons) -> FmtConfig {
    FmtConfig {
        semicolons: mode,
        ..Default::default()
    }
}

#[test]
fn semicolons_are_absent_by_default() {
    assert_eq!(
        fmt("local a = 1\nlocal b = 2\nreturn b\n"),
        "local a = 1\nlocal b = 2\nreturn b\n"
    );
}

#[test]
fn always_terminates_every_statement() {
    assert_eq!(
        fmt_with(
            "local a = 1\nlocal b = 2\nreturn b\n",
            semis(larvae::fmt::config::Semicolons::Always)
        ),
        "local a = 1;\nlocal b = 2;\nreturn b;\n"
    );
}

/*
Luau needs a semicolon before a statement that opens with `(`, or the line
above swallows it as a call. larvae drops the author's semicolons like any
other trivia, so it has to put this one back whatever the setting says.
*/
#[test]
fn the_one_semicolon_luau_requires_survives_every_setting() {
    for mode in [
        larvae::fmt::config::Semicolons::Never,
        larvae::fmt::config::Semicolons::Always,
    ] {
        let out = fmt_with("local a = b\n;(c)()\nreturn a\n", semis(mode));

        assert!(out.contains("local a = b;"), "{out}");
    }
}

/// `as-needed` is the other name for `never`, since Luau's one case is never optional
#[test]
fn as_needed_is_accepted_as_a_name_for_never() {
    let cfg: FmtConfig = toml::from_str("semicolons = \"as-needed\"").expect("parses");

    assert_eq!(cfg.semicolons, larvae::fmt::config::Semicolons::Never);
}

#[test]
fn a_semicolon_lands_before_a_trailing_comment_not_after_it() {
    assert_eq!(
        fmt_with(
            "local a = 1 -- note\nreturn a\n",
            semis(larvae::fmt::config::Semicolons::Always)
        ),
        "local a = 1; -- note\nreturn a;\n"
    );
}

#[test]
fn terminating_every_statement_is_idempotent() {
    let cfg = semis(larvae::fmt::config::Semicolons::Always);
    let once = fmt_with("local a = 1\nif a then\n\treturn a\nend\n", cfg.clone());

    assert_eq!(fmt_with(&once, cfg), once);
}

/// The clearer name for what stylua spells `none`
#[test]
fn as_needed_is_accepted_for_call_parentheses() {
    let cfg: FmtConfig = toml::from_str("call_parentheses = \"as-needed\"").expect("parses");

    assert_eq!(cfg.call_parentheses, larvae::fmt::config::CallParens::None);
}

/*
The bare call form takes one string or one table and nothing else, so a single
identifier keeps its parentheses. `h a` is a syntax error, not terser Luau.
*/
#[test]
fn as_needed_drops_parens_only_where_luau_allows_the_bare_form() {
    let cfg = FmtConfig {
        call_parentheses: larvae::fmt::config::CallParens::None,
        ..Default::default()
    };

    assert_eq!(fmt_with("f(\"s\")\n", cfg.clone()), "f \"s\"\n");
    assert_eq!(fmt_with("g({ t = 1 })\n", cfg.clone()), "g { t = 1 }\n");
    assert_eq!(
        fmt_with("h(a)\n", cfg),
        "h(a)\n",
        "a single name keeps them"
    );
}

// --- final_newline ---------------------------------------------------------

#[test]
fn a_file_ends_with_a_newline_by_default() {
    assert_eq!(fmt("local a = 1"), "local a = 1\n");
}

#[test]
fn the_final_newline_can_be_turned_off() {
    let cfg = FmtConfig {
        final_newline: false,
        ..Default::default()
    };

    assert_eq!(fmt_with("local a = 1\n", cfg), "local a = 1");
}

/*
editorconfig's name for it, so that vocabulary works too.

The test reads the name through `discover`, which is the path a project takes.
A serde alias alone passes a direct parse and still fails there: the merge
writes the whole config to a table first, so the alias arrives as a second key
for one field and serde refuses the pair as a duplicate field.
*/
#[test]
fn insert_final_newline_is_accepted_as_a_name() {
    let dir = tempfile::tempdir().unwrap();
    let over = toml::from_str::<toml::Value>("insert_final_newline = false").unwrap();
    let cfg = FmtConfig::discover(dir.path(), Some(&over)).expect("parses");

    assert!(!cfg.final_newline);
}

/// Both names at once must not read as two fields
#[test]
fn the_two_names_for_the_final_newline_do_not_collide() {
    let dir = tempfile::tempdir().unwrap();
    let over = toml::from_str::<toml::Value>(
        "final_newline = true
insert_final_newline = false",
    )
    .unwrap();

    assert!(FmtConfig::discover(dir.path(), Some(&over)).is_ok());
}

/*
The setting is the one trailing newline only. Whitespace at the end of a line
is invisible and has no reading in which it was intended, so it goes either
way.
*/
#[test]
fn turning_it_off_does_not_bring_back_trailing_whitespace() {
    let cfg = FmtConfig {
        final_newline: false,
        ..Default::default()
    };

    let out = fmt_with("local a = 1   \nlocal b = 2   \n", cfg);

    for line in out.lines() {
        assert_eq!(line, line.trim_end(), "trailing whitespace on {line:?}");
    }
}

#[test]
fn dropping_the_final_newline_is_idempotent() {
    let cfg = FmtConfig {
        final_newline: false,
        ..Default::default()
    };

    let once = fmt_with("local a = 1\n", cfg.clone());

    assert_eq!(fmt_with(&once, cfg), once);
}

/*
Luau refuses to guess when a `(` opens a line after a complete expression:
it reads as a call of the line above and as a new statement equally well.
larvae matches it, so `check` cannot pass a file the real compiler rejects.
*/
#[test]
fn an_ambiguous_call_across_lines_is_refused() {
    let src = "local f = print\nprint(1)\n(f)()\n";
    let err = format(src, &FmtConfig::default()).expect_err("Luau rejects this");

    assert!(format!("{err:#}").contains("ambiguous"), "{err:#}");
}

#[test]
fn a_semicolon_resolves_the_ambiguity() {
    let src = "local f = print\nprint(1);\n(f)()\n";

    assert!(format(src, &FmtConfig::default()).is_ok());
}

/// The `(` is on the callee's line, so nothing is ambiguous
#[test]
fn a_call_whose_arguments_wrap_is_not_ambiguous() {
    assert_eq!(fmt("print(\n\t1,\n\t2\n)\n"), "print(1, 2)\n");
}

#[test]
fn a_chained_call_on_the_next_line_is_not_ambiguous() {
    let out = fmt("local t = {}\nlocal x = t.f(1)\n\t.g(2)\nreturn x\n");

    assert!(out.contains("t.f(1).g(2)"), "{out}");
}

// --- fmt off ---------------------------------------------------------------

/// A file held off in full comes back byte for byte, spacing included.
#[test]
fn a_file_held_off_in_full_is_untouched() {
    let src = "-- larvae: fmt off\nlocal  matrix = {\n\t1,0,0,\n\t0,1,0,\n}\n";

    assert_eq!(fmt(src), src);
}

#[test]
fn a_region_between_two_markers_is_untouched() {
    let src = "local  a   =  1\n-- larvae: fmt off\nlocal  m = {\n\t1,0,\n\t0,1,\n}\n-- larvae: fmt on\nlocal  b   =  2\n";

    assert_eq!(
        fmt(src),
        "local a = 1\n-- larvae: fmt off\nlocal  m = {\n\t1,0,\n\t0,1,\n}\n-- larvae: fmt on\nlocal b = 2\n"
    );
}

#[test]
fn a_count_holds_that_many_lines_below_the_marker() {
    let src = "local  a  = 1\n-- larvae: fmt off(2)\nlocal  x  = 1\nlocal  y  = 2\nlocal  c  = 3\n";

    assert_eq!(
        fmt(src),
        "local a = 1\n-- larvae: fmt off(2)\nlocal  x  = 1\nlocal  y  = 2\nlocal c = 3\n"
    );
}

/// `format` says the same as `fmt`, because an author reaches for either one
#[test]
fn the_format_spelling_holds_a_region_too() {
    let src = "local  a  = 1\n-- larvae: format off\nlocal  m = {1,0}\n-- larvae: format on\nlocal  b  = 2\n";

    assert_eq!(
        fmt(src),
        "local a = 1\n-- larvae: format off\nlocal  m = {1,0}\n-- larvae: format on\nlocal b = 2\n"
    );
}

/// A marker is a comment, so the gap an author leaves below one is theirs
#[test]
fn a_gap_below_an_on_marker_is_kept() {
    let src = "-- larvae: format off\nlocal  m = {1,0}\n-- larvae: format on\n\nlocal b = 2\n";

    assert_eq!(fmt(src), src);
}

/// A project that comes from stylua keeps the markers already in its files.
#[test]
fn styluas_markers_work_too() {
    let src = "local  a  = 1\n-- stylua: ignore start\nlocal  m = {1,0,\n0,1}\n-- stylua: ignore end\nlocal  b  = 2\n";
    let out = fmt(src);

    assert!(out.contains("local  m = {1,0,\n0,1}"), "{out}");
    assert!(out.contains("local a = 1"), "{out}");
}

/// The lines of a held region keep the indentation the author gave them.
#[test]
fn a_region_inside_a_block_keeps_its_own_shape() {
    let src = "local function f()\n\t-- larvae: fmt off\n\tlocal  m = {\n\t\t1,0,\n\t}\n\t-- larvae: fmt on\nend\nreturn f\n";

    assert_eq!(fmt(src), src);
}

#[test]
fn holding_the_formatter_off_is_idempotent() {
    let src =
        "local  a  = 1\n-- larvae: fmt off\nlocal  m = {1,0}\n-- larvae: fmt on\nlocal  b  = 2\n";
    let once = fmt(src);

    assert_eq!(fmt(&once), once);
}

/*
A count that larvae cannot read is an ordinary comment. Were it a flag, it
would hold the formatter off to the end of the file and say nothing.
*/
#[test]
fn a_marker_larvae_cannot_read_formats_as_usual() {
    assert_eq!(
        fmt("local  a  = 1\n-- larvae: fmt off(five)\nlocal  b  = 2\n"),
        "local a = 1\n-- larvae: fmt off(five)\nlocal b = 2\n"
    );
}

/// A lint marker is not a formatter marker.
#[test]
fn a_lint_marker_does_not_hold_the_formatter() {
    assert_eq!(
        fmt("-- larvae: lint off\nlocal  a  = 1\n"),
        "-- larvae: lint off\nlocal a = 1\n"
    );
}

// --- if expressions ---------------------------------------------------------

/// The binding prints as written, in both the statement and the expression form.
#[test]
fn an_if_local_keeps_its_binding() {
    assert_eq!(
        fmt("if   local x:number? =f() then print(x) end"),
        "if local x: number? = f() then\n\tprint(x)\nend\n"
    );
    assert_eq!(
        fmt("local y = if const x=1 then x else 0"),
        "local y = if const x = 1 then x else 0\n"
    );
}

#[test]
fn a_while_local_keeps_its_binding() {
    assert_eq!(
        fmt("while   const line:string? =next() do print(line) end"),
        "while const line: string? = next() do\n\tprint(line)\nend\n"
    );
}

#[test]
fn a_class_keeps_local_and_access() {
    assert_eq!(
        fmt(
            "local  open class Base\nprivate _x:number\npublic   function getX(self) return self._x end\nend"
        ),
        "local open class Base\n\tprivate _x: number\n\tpublic function getX(self)\n\t\treturn self._x\n\tend\nend\n"
    );
}

fn if_cfg(expand: IfExpansion) -> FmtConfig {
    FmtConfig {
        if_expression: IfExpression {
            expand,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// The option is off by default, so no project moves until it asks.
#[test]
fn an_if_expression_stays_on_one_line_by_default() {
    assert_eq!(
        fmt("local a = if bar then 'baz' else 'foo'"),
        "local a = if bar then \"baz\" else \"foo\"\n"
    );
}

#[test]
fn always_opens_an_if_expression_at_every_width() {
    assert_eq!(
        fmt_with(
            "local a = if bar then 'baz' else 'foo'",
            if_cfg(IfExpansion::Always)
        ),
        "local a = if bar then\n\t\"baz\"\nelse\n\t\"foo\"\n"
    );
}

#[test]
fn always_opens_each_arm_of_an_elseif_chain() {
    assert_eq!(
        fmt_with(
            "local a = if x then 1 elseif y then 2 else 3",
            if_cfg(IfExpansion::Always)
        ),
        "local a = if x then\n\t1\nelseif y then\n\t2\nelse\n\t3\n"
    );
}

#[test]
fn when_large_keeps_a_short_expression_on_one_line() {
    assert_eq!(
        fmt_with(
            "local a = if bar then 'baz' else 'foo'",
            if_cfg(IfExpansion::WhenLarge)
        ),
        "local a = if bar then \"baz\" else \"foo\"\n"
    );
}

#[test]
fn when_large_opens_an_expression_over_the_width() {
    let out = fmt_with(
        "local a = if someCondition then 'a rather long branch value' else 'another long branch value'",
        if_cfg(IfExpansion::WhenLarge),
    );

    assert_eq!(
        out,
        "local a = if someCondition then\n\t\"a rather long branch value\"\nelse\n\t\"another long branch value\"\n"
    );
}

/// The width is the boundary, so a project can move it where it wants.
#[test]
fn the_width_decides_where_when_large_opens() {
    let src = "local a = if bar then 'baz' else 'foo'";

    let wide = FmtConfig {
        if_expression: IfExpression {
            expand: IfExpansion::WhenLarge,
            width: 4,
            ..Default::default()
        },
        ..Default::default()
    };

    assert!(fmt_with(src, wide).contains("if bar then\n"));
}

/*
A nested expression waits for the width, whatever the mode says.

`always` at every level gives a stair of keywords for an expression that
reads well on one line.
*/
#[test]
fn a_short_nested_expression_stays_on_one_line_under_always() {
    assert_eq!(
        fmt_with(
            "local a = if x then (if y then 1 else 2) else 3",
            if_cfg(IfExpansion::Always)
        ),
        "local a = if x then\n\t(if y then 1 else 2)\nelse\n\t3\n"
    );
}

#[test]
fn a_nested_expression_over_the_width_opens_as_well() {
    let out = fmt_with(
        "local a = if x then (if someLongCondition then 'a long inner branch' else 'another long inner') else 3",
        if_cfg(IfExpansion::Always),
    );

    // the parentheses take their own lines, so the reader sees where it starts
    assert!(
        out.contains("\t(\n\t\tif someLongCondition then\n"),
        "{out}"
    );
    assert!(out.contains("\t\t\t\"a long inner branch\"\n"), "{out}");
    assert!(out.contains("\n\t)\n"), "{out}");
}

/// A small width reaches the inner expression too.
#[test]
fn the_width_reaches_a_nested_expression() {
    let cfg = FmtConfig {
        if_expression: IfExpression {
            expand: IfExpansion::Always,
            width: 10,
            ..Default::default()
        },
        ..Default::default()
    };

    let out = fmt_with("local a = if x then (if y then 1 else 2) else 3", cfg);

    assert!(out.contains("(\n\t\tif y then\n"), "{out}");
}

#[test]
fn next_line_starts_the_if_below_the_equals() {
    let cfg = FmtConfig {
        if_expression: IfExpression {
            expand: IfExpansion::Always,
            placement: IfPlacement::NextLine,
            ..Default::default()
        },
        ..Default::default()
    };

    assert_eq!(
        fmt_with("local a = if bar then 'baz' else 'foo'", cfg),
        "local a =\n\tif bar then\n\t\t\"baz\"\n\telse\n\t\t\"foo\"\n"
    );
}

/// `next-line` names a layout for an opened expression, not for every one.
#[test]
fn next_line_leaves_an_expression_that_stays_flat_where_it_is() {
    let cfg = FmtConfig {
        if_expression: IfExpression {
            expand: IfExpansion::WhenLarge,
            placement: IfPlacement::NextLine,
            ..Default::default()
        },
        ..Default::default()
    };

    assert_eq!(
        fmt_with("local a = if bar then 'baz' else 'foo'", cfg),
        "local a = if bar then \"baz\" else \"foo\"\n"
    );
}

#[test]
fn the_indent_levels_are_the_projects_to_choose() {
    let cfg = |indent| FmtConfig {
        if_expression: IfExpression {
            expand: IfExpansion::Always,
            indent,
            ..Default::default()
        },
        ..Default::default()
    };

    let src = "local a = if bar then 'baz' else 'foo'";

    assert_eq!(
        fmt_with(src, cfg(2)),
        "local a = if bar then\n\t\t\"baz\"\nelse\n\t\t\"foo\"\n"
    );

    // Zero levels puts the value at the column of its keyword.
    assert_eq!(
        fmt_with(src, cfg(0)),
        "local a = if bar then\n\"baz\"\nelse\n\"foo\"\n"
    );
}

fn leading(expand: IfExpansion) -> FmtConfig {
    FmtConfig {
        if_expression: IfExpression {
            expand,
            style: IfStyle::Leading,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// The keyword starts the line and takes its value.
#[test]
fn the_leading_style_puts_the_keyword_first() {
    assert_eq!(
        fmt_with(
            "local a = if bar then 'baz' else 'foo'",
            leading(IfExpansion::Always)
        ),
        "local a = if bar\n\tthen \"baz\"\n\telse \"foo\"\n"
    );
}

#[test]
fn the_leading_style_gives_each_clause_of_a_chain_a_line() {
    assert_eq!(
        fmt_with(
            "local a = if x then 1 elseif y then 2 else 3",
            leading(IfExpansion::Always)
        ),
        "local a = if x\n\tthen 1\n\telseif y\n\tthen 2\n\telse 3\n"
    );
}

/// Flat, the two styles write the same characters.
#[test]
fn the_leading_style_is_the_same_on_one_line() {
    assert_eq!(
        fmt_with(
            "local a = if bar then 'baz' else 'foo'",
            leading(IfExpansion::WhenLarge)
        ),
        "local a = if bar then \"baz\" else \"foo\"\n"
    );
}

#[test]
fn the_leading_style_takes_next_line_too() {
    let cfg = FmtConfig {
        if_expression: IfExpression {
            expand: IfExpansion::Always,
            style: IfStyle::Leading,
            placement: IfPlacement::NextLine,
            ..Default::default()
        },
        ..Default::default()
    };

    assert_eq!(
        fmt_with("local a = if bar then 'baz' else 'foo'", cfg),
        "local a =\n\tif bar\n\t\tthen \"baz\"\n\t\telse \"foo\"\n"
    );
}

fn next_line(width: usize) -> FmtConfig {
    FmtConfig {
        column_width: width,
        indent_type: IndentType::Spaces,
        indent_width: 4,
        if_expression: IfExpression {
            expand: IfExpansion::Always,
            style: IfStyle::Block,
            placement: IfPlacement::NextLine,
            ..Default::default()
        },
        ..Default::default()
    }
}

/*
A real case, from a terminal UI that builds a line out of colour codes.

The nested expression is an operand of `..` and it sits in parentheses. Two
rules meet here. The parentheses take their own lines, so the reader sees
where the inner expression starts and stops. And the `..` stays on the line
above rather than moving below, because the operand it joins already has
lines of its own.
*/
#[test]
fn a_parenthesised_nested_expression_hangs_off_the_operator() {
    let src = concat!(
        "local option_line =\n",
        "    if option_index == selected then\n",
        "        `{\" \" .. colors.bold.green(\">\")} {index_for_display} {colors.style.underline(option)}` .. (\n",
        "            if submit_on_click then\n",
        "                string.rep(\" \", 4) .. GREEN_BACKGROUND_WITH_WHITE_TEXT .. \" Click again to confirm \" .. colors.codes.RESET\n",
        "            else\n",
        "                \"\"\n",
        "        )\n",
        "    else\n",
        "        `   {index_for_display} {option}`\n",
    );

    // 140 columns, because the inner concat runs to 122 and a narrower
    // budget would break it and say nothing about the shape under test
    assert_eq!(fmt_with(src, next_line(140)), src);
}

/// The same shape holds when the width forces the inner chain to break.
#[test]
fn the_parentheses_keep_their_lines_when_the_inner_chain_breaks() {
    let src = concat!(
        "local option_line =\n",
        "    if selected then\n",
        "        `a` .. (\n",
        "            if submit then\n",
        "                string.rep(\" \", 4) .. GREEN_BACKGROUND .. \" Click again to confirm \" .. colors.codes.RESET\n",
        "            else\n",
        "                \"\"\n",
        "        )\n",
        "    else\n",
        "        `b`\n",
    );

    let out = fmt_with(src, next_line(80));

    assert!(
        out.contains("`a` .. (\n"),
        "the operator stays on the line: {out}"
    );
    assert!(
        out.contains("\n        )\n"),
        "the closer takes its own line: {out}"
    );
    assert!(
        out.contains("string.rep(\" \", 4)\n"),
        "the inner chain breaks at this width: {out}"
    );
    assert_eq!(fmt_with(&out, next_line(80)), out, "and it is stable");
}

/// An `elseif` arm reads the same way as the first one.
#[test]
fn an_elseif_chain_opens_below_the_equals() {
    let src = concat!(
        "local scroller_message =\n",
        "    if current_size.x > 60 then\n",
        "        `Scroll up or down to see more options ({options_window.x}-{options_window.y} of {#options} visible)`\n",
        "    elseif current_size.x > 20 then\n",
        "        `({options_window.x}-{options_window.y}/{#options} visible)`\n",
        "    else\n",
        "        \"pls widen\"\n",
    );

    assert_eq!(fmt_with(src, next_line(120)), src);
}

/// A parenthesised expression that stays on one line keeps its parentheses against it.
#[test]
fn parentheses_that_did_not_open_are_left_alone() {
    assert_eq!(
        fmt_with(
            "local a = if x then (if y then 1 else 2) else 3",
            if_cfg(IfExpansion::Always)
        ),
        "local a = if x then\n\t(if y then 1 else 2)\nelse\n\t3\n"
    );
}

/// An opened expression must still reparse and must still be stable.
#[test]
fn every_if_layout_is_idempotent_and_parses() {
    let sources = [
        "local a = if bar then 'baz' else 'foo'",
        "local a = if x then 1 elseif y then 2 else 3",
        "return if x then 1 else 2",
        "f(if x then 1 else 2)",
        "local t = { a = if x then 1 else 2, b = 3 }",
        "local a = if x then (if y then 1 else 2) else 3",
        "local a = (if x then 1 else 2) + 5",
        "x = if x then 1 else 2",
    ];

    let configs = [
        if_cfg(IfExpansion::Never),
        if_cfg(IfExpansion::Always),
        if_cfg(IfExpansion::WhenLarge),
        FmtConfig {
            if_expression: IfExpression {
                expand: IfExpansion::Always,
                placement: IfPlacement::NextLine,
                style: IfStyle::Block,
                width: 5,
                indent: 2,
            },
            ..Default::default()
        },
        leading(IfExpansion::Always),
        leading(IfExpansion::WhenLarge),
        FmtConfig {
            if_expression: IfExpression {
                expand: IfExpansion::Always,
                placement: IfPlacement::NextLine,
                style: IfStyle::Leading,
                width: 5,
                indent: 2,
            },
            ..Default::default()
        },
    ];

    for src in sources {
        for cfg in &configs {
            let once = fmt_with(src, cfg.clone());
            let twice = fmt_with(&once, cfg.clone());

            assert_eq!(once, twice, "unstable for {src:?}");

            let lexed = larvae::syntax::lexer::lex(&once)
                .unwrap_or_else(|e| panic!("{src:?} gave unlexable output, {}", e.message));

            larvae::syntax::parser::parse(&once, &lexed.toks)
                .unwrap_or_else(|e| panic!("{src:?} gave unparsable output, {}", e.message));

            for line in once.lines() {
                assert_eq!(line, line.trim_end(), "trailing whitespace from {src:?}");
            }
        }
    }
}

// --- table types ---------------------------------------------------------

fn table_types(enabled: bool, width: usize, separator: TypeSeparator) -> FmtConfig {
    FmtConfig {
        table_types: TableTypes {
            enabled,
            width,
            separator,
        },
        ..Default::default()
    }
}

/// The default: a table type wider than 60 opens, one field per line.
#[test]
fn a_wide_table_type_opens_one_field_per_line() {
    let out =
        fmt("type Big = { name: string, health: number, position: Vector3, tags: { string } }\n");

    assert_eq!(
        out,
        "type Big = {\n\tname: string,\n\thealth: number,\n\tposition: Vector3,\n\ttags: { string },\n}\n"
    );
}

#[test]
fn a_small_table_type_keeps_its_line() {
    let src = "type Small = { x: number, y: number }\n";

    assert_eq!(fmt(src), src);
}

/// Every position a type takes gets the same layout.
#[test]
fn annotations_params_returns_and_asserts_all_open() {
    let long = "alpha: number, beta: string, gamma: boolean, delta: Vector3, epsilon: string";

    for src in [
        format!("local x: {{ {long} }} = {{}}\n"),
        format!("local function f(e: {{ {long} }})\nend\n"),
        format!("local function f(): {{ {long} }}\n\treturn {{}}\nend\n"),
        format!("local x = (y :: {{ {long} }})\n"),
    ] {
        let out = fmt(&src);

        // The indent depth differs by position; one field per line is the claim.
        assert!(out.contains("\talpha: number,\n"), "{src} gave {out}");
        assert!(out.contains("\tepsilon: string,\n"), "{src} gave {out}");
        assert!(fmt(&out) == out, "must be a fixed point: {out}");
    }
}

/// The measure is one table alone, so a short nested table keeps its line.
#[test]
fn a_short_nested_table_stays_flat_inside_an_open_one() {
    let out = fmt(
        "type T = { first: string, second: number, inner: { deeply: { nested: boolean } }, last: string }\n",
    );

    assert!(
        out.contains("\tinner: { deeply: { nested: boolean } },\n"),
        "{out}"
    );
}

/// A wide inner table opens, and its parent cannot stay flat around it.
#[test]
fn a_wide_inner_table_opens_its_parent() {
    let out = fmt_with(
        "type T = { inner: { one: number, two: string } }\n",
        table_types(true, 20, TypeSeparator::Comma),
    );

    assert_eq!(
        out,
        "type T = {\n\tinner: {\n\t\tone: number,\n\t\ttwo: string,\n\t},\n}\n"
    );
}

/// The author's separators normalize to the option, flat and open alike.
#[test]
fn the_separator_option_covers_both_layouts() {
    let semi = table_types(true, 60, TypeSeparator::Semicolon);

    assert_eq!(
        fmt_with("type T = { a: number, b: string }\n", semi.clone()),
        "type T = { a: number; b: string }\n"
    );

    let out = fmt_with(
        "type Big = { name: string, health: number, position: Vector3, tags: { string } }\n",
        semi,
    );

    assert!(out.contains("name: string;\n"), "{out}");
    assert!(out.contains("tags: { string };\n"), "{out}");
}

/// The new solver's forms survive: read, write, indexers, intersections.
#[test]
fn solver_forms_survive_the_layout() {
    let out = fmt(
        "type M = { read id: string; write score: number; data: { [string]: number }, list: { string }, tail: boolean }\n",
    );

    assert!(out.contains("\tread id: string,\n"), "{out}");
    assert!(out.contains("\twrite score: number,\n"), "{out}");
    assert!(out.contains("\tdata: { [string]: number },\n"), "{out}");
    assert!(out.contains("\tlist: { string },\n"), "{out}");

    let sect = fmt("type S = { a: number } & { b: string }\n");

    assert_eq!(sect, "type S = { a: number } & { b: string }\n");
}

/// A separator inside generics or an indexer splits no field.
#[test]
fn separators_inside_generics_and_indexers_do_not_split() {
    let src = "type T = { meta: Map<string, Set<number>>, call: (x: number, y: number) -> { ok: boolean } }\n";
    let out = fmt(src);

    assert!(out.contains("\tmeta: Map<string, Set<number>>,\n"), "{out}");
    assert!(
        out.contains("\tcall: (x: number, y: number) -> { ok: boolean },\n"),
        "{out}"
    );
}

/// An author's trailing separator does not make an empty field.
#[test]
fn a_trailing_separator_in_the_source_is_not_a_field() {
    assert_eq!(fmt("type T = { x: number, }\n"), "type T = { x: number }\n");
}

#[test]
fn an_empty_table_type_stays_flat() {
    assert_eq!(fmt("type T = {}\n"), "type T = {}\n");
}

/// Off restores the one line replay, byte for byte.
#[test]
fn disabled_keeps_the_old_output() {
    let cfg = table_types(false, 60, TypeSeparator::Comma);
    let src = "type Big = { name: string, health: number, position: Vector3, tags: { string } }\n";

    assert_eq!(fmt_with(src, cfg.clone()), src);

    // A multi-line alias without comments keeps the author's text when off.
    let wrapped = "type W = {\n\ta: number,\n\tb: string,\n}\n";

    assert_eq!(fmt_with(wrapped, cfg), wrapped);
}

/// A comment inside a table type keeps the author's text, in either mode.
#[test]
fn a_comment_inside_a_table_type_keeps_the_authors_text() {
    let src = "type T = {\n\t-- the id of the row\n\tid: string,\n\tvalue: number,\n}\n";

    assert_eq!(fmt(src), src);
}

/// `type function` holds arbitrary Luau, and the layout never touches it.
#[test]
fn a_type_function_prints_as_written() {
    let src = "type function pick(t)\n\treturn t\nend\n";

    assert_eq!(fmt(src), src);
}

/// An author's manual wrap re-lays by the option, so one style wins.
#[test]
fn an_author_wrapped_short_alias_collapses() {
    assert_eq!(
        fmt("type T = {\n\tx: number,\n\ty: number,\n}\n"),
        "type T = { x: number, y: number }\n"
    );
}

/*
The array type takes no trailing separator.

`{ T }` is a rule of its own in Luau: the element is a type and not a
property, so the parser reads it and then wants the `}`. A separator after it
is a syntax error, which is what a comma on every field writes here. The
formatter must never emit source that does not parse.
*/
#[test]
fn an_opened_array_type_takes_no_trailing_comma() {
    let out = fmt(
        "export type Migrations = { { backwardsCompatible: boolean, migrate: (data: any) -> any } }\n",
    );

    assert_eq!(
        out,
        "export type Migrations = {\n\t{\n\t\tbackwardsCompatible: boolean,\n\t\tmigrate: (data: any) -> any,\n\t}\n}\n"
    );
}

/// A property and an indexer still take theirs; Luau reads a trailing one there.
#[test]
fn a_property_and_an_indexer_keep_their_trailing_comma() {
    let props = fmt("type P = { alpha: string, beta: number, gamma: boolean, delta: Vector3 }\n");
    assert!(props.ends_with("\tdelta: Vector3,\n}\n"), "{props}");

    let indexed = fmt(
        "type I = { [string]: { someFieldName: string, anotherFieldName: number, aThird: boolean } }\n",
    );
    assert!(indexed.contains("\taThird: boolean,\n\t},\n}"), "{indexed}");
}

/// The output of the array layout parses, and a second run does not move it.
#[test]
fn the_array_type_layout_is_stable() {
    let src = "type Rows = { { name: string, health: number, position: Vector3, tags: { string } } }\nreturn nil\n";
    let once = fmt(src);

    assert_eq!(fmt(&once), once, "the second run moved something");

    let lexed = larvae::syntax::lexer::lex(&once).expect("lexes");
    larvae::syntax::parser::parse(&once, &lexed.toks).expect("parses");
}

// --- the order of the properties of a table type -------------------------

fn sorted(order: PropertyOrder, indexer_first: bool) -> FmtConfig {
    FmtConfig {
        sort_table_types: SortTableTypes {
            order,
            indexer_first: Some(indexer_first),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Mixed name lengths, two ties, and an indexer that the author left in the middle.
const ROW: &str = "type Row = { id: string, [number]: any, description: string, hp: number, mana: number, name: string }\n";

/// The default reorders nothing. A formatter must not move code nobody asked it to move.
#[test]
fn the_property_order_of_the_author_is_the_default() {
    assert_eq!(
        fmt(ROW),
        "type Row = {\n\tid: string,\n\t[number]: any,\n\tdescription: string,\n\thp: number,\n\tmana: number,\n\tname: string,\n}\n"
    );
}

/// The shortest name first, and two of one length in alphabetical order.
#[test]
fn ascending_sorts_the_shortest_name_first() {
    assert_eq!(
        fmt_with(ROW, sorted(PropertyOrder::Ascending, true)),
        "type Row = {\n\t[number]: any,\n\thp: number,\n\tid: string,\n\tmana: number,\n\tname: string,\n\tdescription: string,\n}\n"
    );
}

/// The longest name first, and a tie still breaks alphabetically.
#[test]
fn descending_sorts_the_longest_name_first() {
    assert_eq!(
        fmt_with(ROW, sorted(PropertyOrder::Descending, true)),
        "type Row = {\n\t[number]: any,\n\tdescription: string,\n\tmana: number,\n\tname: string,\n\thp: number,\n\tid: string,\n}\n"
    );
}

/*
The toggle decides where an indexer lands, and it only shows under
`descending`. An indexer names nothing, so it measures zero and `ascending`
puts it first either way.
*/
#[test]
fn the_indexer_toggle_decides_where_an_indexer_lands() {
    let ascending = fmt_with(ROW, sorted(PropertyOrder::Ascending, true));

    assert_eq!(
        fmt_with(ROW, sorted(PropertyOrder::Ascending, false)),
        ascending
    );

    assert_eq!(
        fmt_with(ROW, sorted(PropertyOrder::Descending, false)),
        "type Row = {\n\tdescription: string,\n\tmana: number,\n\tname: string,\n\thp: number,\n\tid: string,\n\t[number]: any,\n}\n"
    );
}

/// A short table sorts on its one line too.
#[test]
fn a_flat_table_type_sorts_as_well() {
    assert_eq!(
        fmt_with(
            "type S = { name: string, id: number }\n",
            sorted(PropertyOrder::Ascending, true)
        ),
        "type S = { id: number, name: string }\n"
    );
}

/*
A comment holds its table still.

The emitter prints a type that holds a comment exactly as the author wrote
it, because a token replay has no position to put a comment back. So the
sort cannot separate a comment from the property it sits on, and it leaves
the table alone instead.
*/
#[test]
fn a_comment_holds_the_properties_of_its_table_where_they_are() {
    let src = "type C = {\n\t-- the id of the row\n\tidentifier: string,\n\tx: number,\n}\n";

    assert_eq!(fmt_with(src, sorted(PropertyOrder::Ascending, true)), src);
    assert_eq!(fmt_with(src, sorted(PropertyOrder::Descending, true)), src);
}

/*
A field the sort cannot read leaves the whole table as written. The element
type of `{ string }` names nothing, and a key written as a string carries
quotes that no name length compares against.
*/
#[test]
fn a_field_with_no_name_leaves_its_table_as_written() {
    let cfg = sorted(PropertyOrder::Ascending, true);

    assert_eq!(
        fmt_with("type A = { string }\n", cfg.clone()),
        "type A = { string }\n"
    );

    let quoted = "type Q = { [\"a b\"]: number, zz: string }\n";

    assert_eq!(fmt_with(quoted, cfg), quoted);
}

/// `read` and `write` qualify a name, so they travel with the property.
#[test]
fn a_read_or_write_modifier_travels_with_its_property() {
    assert_eq!(
        fmt_with(
            "type M = { read identifier: string, write hp: number, [string]: any }\n",
            sorted(PropertyOrder::Ascending, true)
        ),
        "type M = { [string]: any, write hp: number, read identifier: string }\n"
    );
}

/// A property named `read` is a name and not a modifier. The `:` after it says which.
#[test]
fn a_property_named_read_sorts_under_that_name() {
    assert_eq!(
        fmt_with(
            "type K = { abcdef: boolean, write: string, read: number }\n",
            sorted(PropertyOrder::Ascending, true)
        ),
        "type K = { read: number, write: string, abcdef: boolean }\n"
    );
}

/// The sort reads the fields the table type layout finds, so `enabled = false` stops it.
#[test]
fn the_sort_needs_the_table_type_layout() {
    let cfg = FmtConfig {
        table_types: TableTypes {
            enabled: false,
            ..Default::default()
        },
        sort_table_types: SortTableTypes {
            order: PropertyOrder::Ascending,
            indexer_first: Some(true),
            ..Default::default()
        },
        ..Default::default()
    };

    let src = "type O = { description: string, id: number }\n";

    assert_eq!(fmt_with(src, cfg), src);
}

/*
Every setting must format its own output to itself, and the output must be in
the same language as the input. A sort that is not a fixed point would move a
property on every run.
*/
#[test]
fn every_property_order_is_idempotent_and_parses() {
    let sources = [
        ROW,
        "type S = { name: string, id: number }\n",
        "type A = { string }\n",
        "type Q = { [\"a b\"]: number, zz: string }\n",
        "type C = {\n\t-- a note\n\tid: string,\n\tx: number,\n}\n",
        "type M = { read identifier: string, write hp: number, [string]: any }\n",
        "type N = { inner: { deep: boolean, a: number }, other: Gamma }\n",
        "local x: { name: string, id: number } = t\n",
        "local function f(a: { name: string, id: number })\nend\n",
        "local x = y :: { name: string, id: number }\n",
    ];

    let mut configs = Vec::new();

    for order in [
        PropertyOrder::None,
        PropertyOrder::Ascending,
        PropertyOrder::Descending,
    ] {
        for indexer_first in [true, false] {
            for column_width in [40, 120] {
                configs.push(FmtConfig {
                    column_width,
                    sort_table_types: SortTableTypes {
                        order,
                        indexer_first: Some(indexer_first),
                        ..Default::default()
                    },
                    ..Default::default()
                });
            }
        }
    }

    for src in sources {
        for cfg in &configs {
            let once = fmt_with(src, cfg.clone());
            let twice = fmt_with(&once, cfg.clone());

            assert_eq!(once, twice, "unstable for {src:?}");

            let lexed = larvae::syntax::lexer::lex(&once)
                .unwrap_or_else(|e| panic!("{src:?} gave unlexable output, {}", e.message));

            larvae::syntax::parser::parse(&once, &lexed.toks)
                .unwrap_or_else(|e| panic!("{src:?} gave unparsable output, {}", e.message));

            for line in once.lines() {
                assert_eq!(line, line.trim_end(), "trailing whitespace from {src:?}");
            }
        }
    }
}

// --- unions and intersections --------------------------------------------

fn operators(expand: TypeExpansion) -> FmtConfig {
    FmtConfig {
        type_operators: TypeOperators { expand },
        ..Default::default()
    }
}

const LONG_UNION: &str =
    "type Long = AlphaAlphaAlpha | BetaBetaBetaBeta | GammaGammaGamma | DeltaDeltaDelta\n";

/// `auto` keeps one line while the chain fits the column.
#[test]
fn auto_keeps_a_chain_that_fits_on_one_line() {
    assert_eq!(fmt(LONG_UNION), LONG_UNION);
}

/// Issue 45: past `column_width`, `auto` opens one member per line.
#[test]
fn auto_opens_a_chain_past_the_column() {
    assert_eq!(
        fmt_with(LONG_UNION, narrow(40)),
        "type Long =\n\t| AlphaAlphaAlpha\n\t| BetaBetaBetaBeta\n\t| GammaGammaGamma\n\t| DeltaDeltaDelta\n"
    );

    let src = "type AddFunction =\n\t& (<Ps..., Rs...>(self: any, trackable: (Ps...) -> Rs..., Ps...) -> (Ps...) -> Rs...)\n\t& (<T>(self: any, trackable: T & {}) -> T)\n\t& ((self: any, trackable: thread) -> thread)\n";
    assert_eq!(fmt(src), src);
}

/// A table type that opened keeps the chain on the lines it gives.
#[test]
fn auto_keeps_an_open_table_in_its_chain() {
    let src = "type P = {\n\talpha: number,\n\tbeta: string,\n\tgamma: boolean,\n\tdelta: Vector3,\n} & Base\n";
    assert_eq!(fmt(src), src);
}

/// `always` gives every member a line, with the operator leading it.
#[test]
fn always_opens_every_member_under_its_operator() {
    assert_eq!(
        fmt_with(
            "type U = Alpha | Beta | Gamma\n",
            operators(TypeExpansion::Always)
        ),
        "type U =\n\t| Alpha\n\t| Beta\n\t| Gamma\n"
    );
}

/// `fill` packs members onto each line, and keeps a chain that fits.
#[test]
fn fill_packs_members_up_to_the_column() {
    let cfg = || FmtConfig {
        column_width: 40,
        ..operators(TypeExpansion::Fill)
    };
    let out = fmt_with(LONG_UNION, cfg());

    assert_eq!(
        out,
        "type Long = AlphaAlphaAlpha\n\t| BetaBetaBetaBeta | GammaGammaGamma\n\t| DeltaDeltaDelta\n"
    );
    assert_eq!(fmt_with(&out, cfg()), out);
    assert_eq!(fmt_with("type U = A | B\n", cfg()), "type U = A | B\n");
}

/// The same option covers an intersection. One shape takes one setting.
#[test]
fn always_opens_an_intersection_too() {
    assert_eq!(
        fmt_with(
            "type I = { a: number } & { b: string }\n",
            operators(TypeExpansion::Always)
        ),
        "type I =\n\t& { a: number }\n\t& { b: string }\n"
    );
}

/// Every position a type takes gets the same layout.
#[test]
fn always_reaches_every_type_position() {
    let cfg = operators(TypeExpansion::Always);

    for src in [
        "local x: Alpha | Beta = nil\n",
        "local function f(a: Alpha | Beta)\nend\n",
        "local function f(): Alpha | Beta\n\treturn nil\nend\n",
        "local x = y :: Alpha | Beta\n",
    ] {
        let out = fmt_with(src, cfg.clone());

        assert!(out.contains("| Alpha\n"), "{src} gave {out}");
        assert!(out.contains("| Beta"), "{src} gave {out}");
    }
}

/// A chain inside a member follows the option at that level as well.
#[test]
fn a_nested_chain_opens_with_its_parent() {
    assert_eq!(
        fmt_with(
            "type N = { inner: Alpha | Beta } | nil\n",
            operators(TypeExpansion::Always)
        ),
        "type N =\n\t| {\n\t\tinner:\n\t\t\t| Alpha\n\t\t\t| Beta,\n\t}\n\t| nil\n"
    );
}

/*
`never` holds the line over `table_types.width`. The same source opens the
table under the default, which is what the option overrides.
*/
#[test]
fn never_holds_one_line_over_the_table_type_width() {
    let src = "type W = { alpha: number, beta: string, gamma: boolean, delta: Vector3 } | nil\n";

    assert_eq!(fmt_with(src, operators(TypeExpansion::Never)), src);

    assert_eq!(
        fmt(src),
        "type W = {\n\talpha: number,\n\tbeta: string,\n\tgamma: boolean,\n\tdelta: Vector3,\n} | nil\n"
    );
}

/// `column_width` outranks `never`, so a line that cannot fit opens anyway.
#[test]
fn column_width_outranks_never() {
    let cfg = FmtConfig {
        column_width: 40,
        type_operators: TypeOperators {
            expand: TypeExpansion::Never,
        },
        ..Default::default()
    };

    assert_eq!(
        fmt_with(LONG_UNION, cfg),
        "type Long =\n\t| AlphaAlphaAlpha\n\t| BetaBetaBetaBeta\n\t| GammaGammaGamma\n\t| DeltaDeltaDelta\n"
    );
}

/// A chain that fits keeps its line under `never`, and the members join with one space.
#[test]
fn never_keeps_a_chain_that_fits_on_its_line() {
    let src = "type U = Alpha | Beta | Gamma\n";

    assert_eq!(fmt_with(src, operators(TypeExpansion::Never)), src);
}

/*
Luau allows a leading `|`, and an opened chain writes one. So the second
pass reads a chain the first pass wrote and reaches the same members.
*/
#[test]
fn a_leading_operator_reads_as_the_chain_it_opens() {
    let src = "type L = | Alpha | Beta\n";

    assert_eq!(
        fmt_with(src, operators(TypeExpansion::Always)),
        "type L =\n\t| Alpha\n\t| Beta\n"
    );

    assert_eq!(
        fmt_with(src, operators(TypeExpansion::Never)),
        "type L = Alpha | Beta\n"
    );
}

/// An operator inside `<>` or `()` belongs to no chain of this level.
#[test]
fn an_operator_inside_brackets_opens_nothing() {
    let cfg = operators(TypeExpansion::Always);

    for src in [
        "type G = Map<Alpha | Beta, Gamma>\n",
        "type P = (Alpha | Beta)?\n",
    ] {
        assert_eq!(fmt_with(src, cfg.clone()), src, "{src}");
    }
}

/*
Every setting of both options must format its own output to itself, and the
output must be in the same language as the input.
*/
#[test]
fn every_type_layout_is_idempotent_and_parses() {
    let sources = [
        ROW,
        LONG_UNION,
        "type U = Alpha | Beta | Gamma\n",
        "type L = | Alpha | Beta\n",
        "type I = { a: number } & { b: string }\n",
        "type N = { inner: Alpha | Beta, other: Gamma } | nil\n",
        "type W = { alpha: number, beta: string, gamma: boolean, delta: Vector3 } | nil\n",
        "type A = { string }\n",
        "type C = {\n\t-- a note\n\tid: string,\n\tx: number,\n}\n",
        "type M = { read identifier: string, write hp: number, [string]: any }\n",
        "local x: Alpha | Beta = nil\n",
        "local function f(a: Alpha | Beta): Gamma | Delta\n\treturn a\nend\n",
        "local x = y :: Alpha | Beta\n",
        "type Fn = (a: number) -> string | nil\n",
        "type G = Map<string, Set<number>> | Alpha\n",
    ];

    let mut configs = Vec::new();

    for order in [
        PropertyOrder::None,
        PropertyOrder::Ascending,
        PropertyOrder::Descending,
    ] {
        for indexer_first in [true, false] {
            for expand in [
                TypeExpansion::Auto,
                TypeExpansion::Always,
                TypeExpansion::Never,
            ] {
                for column_width in [40, 120] {
                    configs.push(FmtConfig {
                        column_width,
                        sort_table_types: SortTableTypes {
                            order,
                            indexer_first: Some(indexer_first),
                            ..Default::default()
                        },
                        type_operators: TypeOperators { expand },
                        ..Default::default()
                    });
                }
            }
        }
    }

    for src in sources {
        for cfg in &configs {
            let once = fmt_with(src, cfg.clone());
            let twice = fmt_with(&once, cfg.clone());

            assert_eq!(once, twice, "unstable for {src:?}");

            let lexed = larvae::syntax::lexer::lex(&once)
                .unwrap_or_else(|e| panic!("{src:?} gave unlexable output, {}", e.message));

            larvae::syntax::parser::parse(&once, &lexed.toks)
                .unwrap_or_else(|e| panic!("{src:?} gave unparsable output, {}", e.message));

            for line in once.lines() {
                assert_eq!(line, line.trim_end(), "trailing whitespace from {src:?}");
            }
        }
    }
}

// --- classes and export by value -----------------------------------------

#[test]
fn a_class_formats_one_member_per_line() {
    let src = "open class Animal\n\tpublic species: string\n\tfunction speak(self)\n\t\treturn \"...\"\n\tend\nend\n";

    assert_eq!(fmt(src), src);
}

#[test]
fn an_extends_clause_and_export_survive() {
    let src = "export class Cat extends Animal\n\tfunction speak(self)\n\t\treturn \"meow\"\n\tend\nend\n";

    assert_eq!(fmt(src), src);
}

/// A wide table type in a field opens exactly as it does on a binding.
#[test]
fn a_field_annotation_takes_the_table_type_layout() {
    let out = fmt(
        "class C\n\tpublic stats: { health: number, stamina: number, position: Vector3, tags: { string } }\nend\n",
    );

    assert!(
        out.contains("\tpublic stats: {\n\t\thealth: number,\n"),
        "{out}"
    );
}

/// A comment between members keeps the class as the author wrote it.
#[test]
fn a_comment_inside_a_class_keeps_the_authors_text() {
    let src = "class C\n\t-- the species tag\n\tpublic species: string\nend\n";

    assert_eq!(fmt(src), src);
}

#[test]
fn export_by_value_prints_as_written() {
    for src in [
        "export local version = \"5.1\"\n",
        "export const TAU = math.pi * 2\n",
        "export function init() end\n",
    ] {
        assert_eq!(fmt(src), src);
    }
}

/// The access modifiers hold in every position, the indexer included.
#[test]
fn read_and_write_modifiers_survive_types() {
    let src = "type Cell = { read value: number, write dirty: boolean }\n\
               type Store = { read [string]: number }\n\
               local box: { read data: { string } } = { data = {} }\n";
    let out = fmt(src);

    assert_eq!(out, src);
    assert_eq!(fmt(&out), out, "fixed point");
}

// --- function calls and declarations ----------------------------------------

fn calls(expand: ListExpansion, style: CallStyle) -> FmtConfig {
    FmtConfig {
        function_call: FunctionCall {
            expand,
            style,
            indent: 1,
        },
        ..Default::default()
    }
}

fn decls(expand: ListExpansion) -> FmtConfig {
    FmtConfig {
        function_declaration: FunctionDeclaration { expand, indent: 1 },
        ..Default::default()
    }
}

const HUG_SOURCE: &str = "Colors:Apply(frame, \"Rarity\", rarity, { Children = { stroke, } })";

/// The options are off by default, so no project moves until it asks.
#[test]
fn a_call_keeps_its_layout_by_default() {
    assert_eq!(fmt("f(a, b, c)"), "f(a, b, c)\n");
    assert_eq!(fmt("function f(a, b) end"), "function f(a, b) end\n");
}

/*
The last argument holds the shape, and the ones before it stay put.

A trailing comma inside the table keeps it open, and an open table opens the
call around it. One-per-line answers that by giving every argument a line.
hug-last answers it by leaving them where they are.
*/
#[test]
fn hug_last_keeps_the_arguments_on_the_line_of_the_call() {
    let out = fmt_with(
        HUG_SOURCE,
        calls(ListExpansion::WhenNeeded, CallStyle::HugLast),
    );

    assert_eq!(
        out,
        "Colors:Apply(frame, \"Rarity\", rarity, {\n\tChildren = {\n\t\tstroke,\n\t},\n})\n"
    );
}

#[test]
fn one_per_line_gives_every_argument_a_line() {
    let out = fmt_with(
        HUG_SOURCE,
        calls(ListExpansion::WhenNeeded, CallStyle::OnePerLine),
    );

    assert!(out.starts_with("Colors:Apply(\n\tframe,\n"), "{out}");
}

/*
Only a value that reads as a block earns the style.

A call of plain arguments has nothing there to hold the shape, so hugging the
last one would leave a list that runs off the right with no block to show for
it.
*/
#[test]
fn hug_last_falls_back_where_the_last_argument_is_not_a_block() {
    let src = "someFunction(argumentNumberOne, argumentNumberTwo, argumentNumberThree, argumentNumberFour, argumentNumberFive, argumentSix)";
    let out = fmt_with(src, calls(ListExpansion::WhenNeeded, CallStyle::HugLast));

    assert!(out.contains("(\n\targumentNumberOne,\n"), "{out}");
}

#[test]
fn always_opens_a_call_at_every_width() {
    assert_eq!(
        fmt_with(
            "f(a, b)",
            calls(ListExpansion::Always, CallStyle::OnePerLine)
        ),
        "f(\n\ta,\n\tb\n)\n"
    );
}

/// `always` decides the list, so there is nothing left for a style to hug.
#[test]
fn always_wins_over_hug_last() {
    let out = fmt_with(HUG_SOURCE, calls(ListExpansion::Always, CallStyle::HugLast));

    assert!(out.starts_with("Colors:Apply(\n\tframe,\n"), "{out}");
}

/// `never` holds the list on one line, whatever the width says.
#[test]
fn never_keeps_a_long_call_on_one_line() {
    let src = "someFunction(argumentNumberOne, argumentNumberTwo, argumentNumberThree, argumentNumberFour, argumentNumberFive, argumentSix)";
    let out = fmt_with(src, calls(ListExpansion::Never, CallStyle::OnePerLine));

    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(
        out.len() > 120,
        "the line is meant to run past the width: {out}"
    );
}

/// A value inside a list that never opens can still open on its own.
#[test]
fn never_still_opens_a_table_inside_the_list() {
    let out = fmt_with(
        HUG_SOURCE,
        calls(ListExpansion::Never, CallStyle::OnePerLine),
    );

    assert!(out.contains("{\n\tChildren"), "{out}");
    assert!(
        out.starts_with("Colors:Apply(frame,"),
        "the list stayed flat: {out}"
    );
}

#[test]
fn a_declaration_opens_when_it_is_told_to() {
    let out = fmt_with(
        "function Component(t: { foo: number }, t1: number, t2: string): number\n\treturn 2\nend",
        decls(ListExpansion::Always),
    );

    assert_eq!(
        out,
        "function Component(\n\tt: { foo: number },\n\tt1: number,\n\tt2: string\n): number\n\treturn 2\nend\n"
    );
}

/// The two tables are separate, so one does not move the other.
#[test]
fn declarations_and_calls_are_decided_apart() {
    let out = fmt_with(
        "f(a, b)\nfunction g(c, d) end\n",
        decls(ListExpansion::Always),
    );

    assert!(out.starts_with("f(a, b)\n"), "the call is untouched: {out}");
    assert!(out.contains("function g(\n\tc,\n\td\n)"), "{out}");
}

#[test]
fn the_indent_levels_of_a_call_are_the_projects_to_choose() {
    let cfg = FmtConfig {
        function_call: FunctionCall {
            expand: ListExpansion::Always,
            style: CallStyle::OnePerLine,
            indent: 2,
        },
        ..Default::default()
    };

    assert_eq!(fmt_with("f(a)", cfg), "f(\n\t\ta\n)\n");
}

/*
`never` and `magic_trailing_comma` govern different things, so they agree.

`never` holds the argument list on one line. The trailing comma holds the
table open. Neither one asks the other for permission, and the result is the
table open inside a list that stayed flat.
*/
#[test]
fn never_and_a_magic_trailing_comma_do_not_fight() {
    let cfg = FmtConfig {
        function_call: FunctionCall {
            expand: ListExpansion::Never,
            style: CallStyle::OnePerLine,
            indent: 1,
        },
        magic_trailing_comma: true,
        ..Default::default()
    };

    assert_eq!(
        fmt_with("f(a, b, { x = 1, })", cfg.clone()),
        "f(a, b, {\n\tx = 1,\n})\n"
    );

    /*
    A table that is not the last argument opens where it stands, and the
    arguments after it carry on from the closing brace. This is the shape the
    option asks for: the list does not break, so there is nowhere else for
    them to go.
    */
    assert_eq!(
        fmt_with("f(a, { x = 1, }, b)", cfg),
        "f(a, {\n\tx = 1,\n}, b)\n"
    );
}

/*
Where the table is the last argument, `never` writes what `hug-last` writes.

The two reach it by different routes, and they part company as soon as the
table is not last: `hug-last` has no block at the end to hold the shape, so it
opens one per line, while `never` keeps the list flat whatever sits where.
*/
#[test]
fn never_and_hug_last_agree_on_a_trailing_table_and_not_on_a_middle_one() {
    let never = FmtConfig {
        function_call: FunctionCall {
            expand: ListExpansion::Never,
            style: CallStyle::OnePerLine,
            indent: 1,
        },
        ..Default::default()
    };

    let hug = calls(ListExpansion::WhenNeeded, CallStyle::HugLast);

    let trailing = "f(a, b, { x = 1, })";
    assert_eq!(
        fmt_with(trailing, never.clone()),
        fmt_with(trailing, hug.clone())
    );

    let middle = "f(a, { x = 1, }, b)";
    assert_ne!(fmt_with(middle, never), fmt_with(middle, hug));
}

/// Every layout must reparse and must be stable.
#[test]
fn every_list_layout_is_idempotent_and_parses() {
    let sources = [
        HUG_SOURCE,
        "f(a, b, c)",
        "f()",
        "f(function() return 1 end)",
        "function g(a: number, b: string): boolean\n\treturn true\nend",
        "obj:method(1, { x = 2 })",
    ];

    let configs = [
        calls(ListExpansion::WhenNeeded, CallStyle::HugLast),
        calls(ListExpansion::Always, CallStyle::OnePerLine),
        calls(ListExpansion::Never, CallStyle::OnePerLine),
        decls(ListExpansion::Always),
        decls(ListExpansion::Never),
    ];

    for src in sources {
        for cfg in &configs {
            let once = fmt_with(src, cfg.clone());
            let twice = fmt_with(&once, cfg.clone());

            assert_eq!(once, twice, "unstable for {src:?}");

            let lexed = larvae::syntax::lexer::lex(&once)
                .unwrap_or_else(|e| panic!("{src:?} gave unlexable output, {}", e.message));

            larvae::syntax::parser::parse(&once, &lexed.toks)
                .unwrap_or_else(|e| panic!("{src:?} gave unparsable output, {}", e.message));

            for line in once.lines() {
                assert_eq!(line, line.trim_end(), "trailing whitespace from {src:?}");
            }
        }
    }
}

// --- prefer_const -----------------------------------------------------------

fn const_cfg(enabled: bool, mutated_tables_stay_local: bool) -> FmtConfig {
    FmtConfig {
        prefer_const: PreferConst {
            enabled,
            mutated_tables_stay_local,
        },
        ..Default::default()
    }
}

/// Off by default, because it rewrites a keyword and not a space.
#[test]
fn a_local_keeps_its_keyword_by_default() {
    assert_eq!(fmt("local x = 1\nprint(x)\n"), "local x = 1\nprint(x)\n");
}

#[test]
fn a_local_that_nothing_reassigns_becomes_const() {
    assert_eq!(
        fmt_with("local x = 1\nprint(x)\n", const_cfg(true, false)),
        "const x = 1\nprint(x)\n"
    );
}

/// Luau enforces `const`, so a name something assigns has to keep `local`.
#[test]
fn a_reassigned_local_keeps_its_keyword() {
    assert_eq!(
        fmt_with("local x = 1\nx = 2\nprint(x)\n", const_cfg(true, false)),
        "local x = 1\nx = 2\nprint(x)\n"
    );
}

/*
Two forms cannot take `const`, and each would be a syntax error.

`const x` is "Missing initializer in const declaration". And `const` binds the
declaration and not one name in it, so a multi name local moves only when
every name in it qualifies.
*/
#[test]
fn the_forms_that_cannot_take_const_keep_their_keyword() {
    assert_eq!(
        fmt_with("local x\nx = 1\nprint(x)\n", const_cfg(true, false)),
        "local x\nx = 1\nprint(x)\n"
    );

    assert_eq!(
        fmt_with(
            "local a, b = 1, 2\nb = 3\nprint(a, b)\n",
            const_cfg(true, false)
        ),
        "local a, b = 1, 2\nb = 3\nprint(a, b)\n"
    );

    assert_eq!(
        fmt_with("local a, b = 1, 2\nprint(a, b)\n", const_cfg(true, false)),
        "const a, b = 1, 2\nprint(a, b)\n"
    );
}

/*
A mutated table moves by default, and the option holds it back.

`const t = {}` followed by `t.x = 1` compiles: Luau enforces `const` against
reassignment of the name and says nothing about the value.
*/
#[test]
fn the_option_keeps_local_on_a_mutated_table() {
    let src = "local t = {}\nt.x = 1\nprint(t)\n";

    assert_eq!(
        fmt_with(src, const_cfg(true, false)),
        "const t = {}\nt.x = 1\nprint(t)\n"
    );
    assert_eq!(fmt_with(src, const_cfg(true, true)), src);

    let inserted = "local u = {}\ntable.insert(u, 1)\nprint(u)\n";
    assert_eq!(fmt_with(inserted, const_cfg(true, true)), inserted);
}

/// The rewrite has to reparse and has to be stable.
#[test]
fn the_const_rewrite_is_idempotent_and_parses() {
    let sources = [
        "local x = 1\nprint(x)\n",
        "local t = {}\nt.x = 1\nprint(t)\n",
        "const already = 1\nprint(already)\n",
        "local a, b = 1, 2\nprint(a, b)\n",
        "local f = function() end\nf()\n",
    ];

    for src in sources {
        for cfg in [const_cfg(true, false), const_cfg(true, true)] {
            let once = fmt_with(src, cfg.clone());
            let twice = fmt_with(&once, cfg);

            assert_eq!(once, twice, "unstable for {src:?}");

            let lexed = larvae::syntax::lexer::lex(&once)
                .unwrap_or_else(|e| panic!("{src:?} gave unlexable output, {}", e.message));

            larvae::syntax::parser::parse(&once, &lexed.toks)
                .unwrap_or_else(|e| panic!("{src:?} gave unparsable output, {}", e.message));
        }
    }
}

// --- unused_imports --------------------------------------------------------

fn imports(mode: UnusedImports) -> FmtConfig {
    FmtConfig {
        unused_imports: mode,
        ..Default::default()
    }
}

/*
`ignore` is the default, and the default has to change nothing.

`require` runs a module the first time a file asks for it, so a module can do
its work by being required at all. Larvae cannot see inside that file, so the
project decides.
*/
#[test]
fn unused_imports_are_left_alone_by_default() {
    let src = "local Dead = require(\"@pkg/Dead\")\nreturn 1\n";

    assert_eq!(fmt(src), src);
    assert_eq!(fmt_with(src, imports(UnusedImports::Ignore)), src);
}

#[test]
fn underscore_marks_the_name_and_keeps_the_require() {
    let src = "local Dead = require(\"@pkg/Dead\")\nreturn 1\n";

    assert_eq!(
        fmt_with(src, imports(UnusedImports::Underscore)),
        "local _Dead = require(\"@pkg/Dead\")\nreturn 1\n"
    );
}

#[test]
fn remove_deletes_the_declaration() {
    let src = "local Dead = require(\"@pkg/Dead\")\nreturn 1\n";

    assert_eq!(fmt_with(src, imports(UnusedImports::Remove)), "return 1\n");
}

/*
A name that only a type reads is used, and this is the case the option turns
on for.

The parser consumes type syntax for its extent and does not interpret it, so
a walk of the expressions never sees `jecs` again. To delete that line breaks
the type below it. The resolver recovers the reference, because
`unused_variable` had the same defect and it was fixed there.
*/
#[test]
fn an_import_that_only_a_type_uses_survives_both_modes() {
    let src = "local jecs = require(\"@pkg/jecs\")\n\ntype Component = jecs.Component\n\nreturn nil :: Component?\n";

    assert_eq!(fmt_with(src, imports(UnusedImports::Remove)), src);
    assert_eq!(fmt_with(src, imports(UnusedImports::Underscore)), src);
}

/// The same holds for a type nested inside another one.
#[test]
fn an_import_used_deep_inside_a_type_survives() {
    let src = "local Deep = require(\"@pkg/Deep\")\n\ntype Held = { field: Deep.Thing }\n\nreturn nil :: Held?\n";

    assert_eq!(fmt_with(src, imports(UnusedImports::Remove)), src);
}

/// An import the code reads is untouched, whatever the mode says.
#[test]
fn a_used_import_is_never_touched() {
    let src = "local Used = require(\"@pkg/Used\")\n\nreturn Used.make()\n";

    for mode in [
        UnusedImports::Ignore,
        UnusedImports::Underscore,
        UnusedImports::Remove,
    ] {
        assert_eq!(fmt_with(src, imports(mode)), src, "{mode:?} changed it");
    }
}

/*
A name that already opens with `_` says it is unused.

That is the convention `unused_variable` reads, so under `underscore` there
is nothing left to do, and under `remove` the author marked the line and
asked for it to stay.
*/
#[test]
fn a_name_already_marked_is_left_as_it_is() {
    let src = "local _Dead = require(\"@pkg/Dead\")\nreturn 1\n";

    assert_eq!(fmt_with(src, imports(UnusedImports::Underscore)), src);
    assert_eq!(fmt_with(src, imports(UnusedImports::Remove)), src);
}

/*
A removal keeps every comment.

A formatter may rewrite code. It may not delete prose, and the comment check
enforces that: an earlier cut of this pass moved the cursor past the
statement, and the check refused the whole file rather than lose a line of
someone's writing.
*/
#[test]
fn removing_an_import_keeps_the_comments_around_it() {
    let src =
        "-- the dead one\nlocal Dead = require(\"@pkg/Dead\")\n-- a trailing thought\n\nreturn 1\n";
    let out = fmt_with(src, imports(UnusedImports::Remove));

    assert!(!out.contains("require"), "the declaration stayed: {out}");
    assert!(out.contains("-- the dead one"), "{out}");
    assert!(out.contains("-- a trailing thought"), "{out}");
}

/// A `fmt off` region means the author writes those lines, removal included.
#[test]
fn a_held_off_import_is_not_removed() {
    let src =
        "-- larvae: fmt off\nlocal Dead = require(\"@pkg/Dead\")\n-- larvae: fmt on\nreturn 1\n";

    assert_eq!(fmt_with(src, imports(UnusedImports::Remove)), src);
    assert_eq!(fmt_with(src, imports(UnusedImports::Underscore)), src);
}

/// A declaration that binds more than one name is left alone, which is conservative.
#[test]
fn a_multi_name_declaration_is_left_alone() {
    let src = "local A, B = require(\"@pkg/A\"), require(\"@pkg/B\")\nreturn 1\n";

    assert_eq!(fmt_with(src, imports(UnusedImports::Remove)), src);
}

/// A local that holds anything else is not an import, so nothing here reaches it.
#[test]
fn only_a_require_counts_as_an_import() {
    let src = "local dead = 1\nreturn 2\n";

    assert_eq!(fmt_with(src, imports(UnusedImports::Remove)), src);
    assert_eq!(fmt_with(src, imports(UnusedImports::Underscore)), src);
}

/// Both modes have to reach a nested scope, and leave a legal block behind.
#[test]
fn a_dead_import_inside_a_function_is_handled() {
    let src = "local function f()\n\tlocal Dead = require(\"@pkg/Dead\")\nend\n\nreturn f\n";

    // The body is empty once the require goes, and an empty function collapses.
    assert_eq!(
        fmt_with(src, imports(UnusedImports::Remove)),
        "local function f() end\n\nreturn f\n"
    );
    assert_eq!(
        fmt_with(src, imports(UnusedImports::Underscore)),
        "local function f()\n\tlocal _Dead = require(\"@pkg/Dead\")\nend\n\nreturn f\n"
    );
}

/*
Both modes settle after one pass.

`underscore` is the case to watch: a second run must not produce `__Dead`.
The `_` prefix check is what stops it, and it is the same check that leaves
an author's own `_name` alone.
*/
#[test]
fn both_modes_are_stable() {
    let src = "-- a note\nlocal Dead = require(\"@pkg/Dead\")\nlocal jecs = require(\"@pkg/jecs\")\n\ntype C = jecs.Component\n\nreturn nil :: C?\n";

    for mode in [UnusedImports::Underscore, UnusedImports::Remove] {
        let once = fmt_with(src, imports(mode));
        let twice = fmt_with(&once, imports(mode));

        assert_eq!(once, twice, "{mode:?} did not settle");
    }
}

// --- the value table sort, the size orders, and the function style -------

/*
A value table keeps its order until the project asks. The sort is off by
default, because a value table is data and moving a field moves the value
with it.
*/
#[test]
fn a_value_table_keeps_its_order_by_default() {
    let src = "local t = { zeta = 1, alpha = 2 }\nreturn t\n";

    assert_eq!(fmt_with(src, FmtConfig::default()), src);
}

/// On, it sorts by the same orders the type sort takes.
#[test]
fn a_value_table_sorts_when_the_project_asks() {
    let cfg = |order| FmtConfig {
        sort_tables: larvae::fmt::config::SortTables { order },
        ..Default::default()
    };

    let src = "local t = { zeta = 1, al = 2, mid = 3 }\nreturn t\n";

    assert_eq!(
        fmt_with(src, cfg(PropertyOrder::Alphabetical)),
        "local t = { al = 2, mid = 3, zeta = 1 }\nreturn t\n"
    );
    assert_eq!(
        fmt_with(src, cfg(PropertyOrder::Ascending)),
        "local t = { al = 2, mid = 3, zeta = 1 }\nreturn t\n"
    );
}

/*
A positional field is order as data, and a comment cannot move with the
field it describes. One of either keeps the whole table as written.
*/
#[test]
fn the_value_sort_leaves_a_table_it_cannot_read_whole() {
    let cfg = FmtConfig {
        sort_tables: larvae::fmt::config::SortTables {
            order: PropertyOrder::Alphabetical,
        },
        ..Default::default()
    };

    let positional = "local t = { zeta = 1, 5, alpha = 2 }\nreturn t\n";
    assert_eq!(fmt_with(positional, cfg.clone()), positional);

    let commented = "local t = {\n\tzeta = 1, -- the last one\n\talpha = 2,\n}\nreturn t\n";
    assert_eq!(fmt_with(commented, cfg), commented);
}

/*
The separators are the emitter's, so a sorted table cannot leave a `;`
behind, and the trailing comma the magic option reads still opens it.
*/
#[test]
fn a_sorted_table_keeps_one_separator_and_its_magic_comma() {
    let cfg = FmtConfig {
        magic_trailing_comma: true,
        sort_tables: larvae::fmt::config::SortTables {
            order: PropertyOrder::Alphabetical,
        },
        ..Default::default()
    };

    let out = fmt_with("local t = {\n\tzeta = 1;\n\talpha = 2,\n}\nreturn t\n", cfg);

    assert!(!out.contains(';'), "{out}");
    assert_eq!(out, "local t = {\n\talpha = 2,\n\tzeta = 1,\n}\nreturn t\n");
}

/// The size orders measure the whole field, not the name.
#[test]
fn the_size_orders_measure_the_field() {
    let cfg = |order| FmtConfig {
        sort_table_types: SortTableTypes {
            order,
            indexer: larvae::fmt::config::IndexerPosition::Sorted,
            ..Default::default()
        },
        ..Default::default()
    };

    // `ab` names less than `long` and its field is the wider of the two.
    let src = "type T = { ab: SomeVeryLongTypeName, long: no }\nreturn nil\n";

    assert_eq!(
        fmt_with(src, cfg(PropertyOrder::SizeAscending)),
        "type T = { long: no, ab: SomeVeryLongTypeName }\nreturn nil\n"
    );
    assert_eq!(
        fmt_with(src, cfg(PropertyOrder::SizeDescending)),
        "type T = { ab: SomeVeryLongTypeName, long: no }\nreturn nil\n"
    );
}

/// The indexer takes the place the option names, and `sorted` gives it none.
#[test]
fn the_indexer_takes_its_position() {
    let cfg = |indexer| FmtConfig {
        sort_table_types: SortTableTypes {
            order: PropertyOrder::Alphabetical,
            indexer,
            ..Default::default()
        },
        ..Default::default()
    };

    use larvae::fmt::config::IndexerPosition;

    let src = "type T = { foo: number, [number]: string, bar: number }\nreturn nil\n";

    assert_eq!(
        fmt_with(src, cfg(IndexerPosition::First)),
        "type T = { [number]: string, bar: number, foo: number }\nreturn nil\n"
    );
    assert_eq!(
        fmt_with(src, cfg(IndexerPosition::Last)),
        "type T = { bar: number, foo: number, [number]: string }\nreturn nil\n"
    );
}

/*
Two fields that measure the same land in one order and stay there. A
second format finds them as the first left them.
*/
#[test]
fn a_tie_sorts_the_same_way_every_run() {
    let cfg = FmtConfig {
        sort_tables: larvae::fmt::config::SortTables {
            order: PropertyOrder::SizeAscending,
        },
        sort_table_types: SortTableTypes {
            order: PropertyOrder::SizeAscending,
            ..Default::default()
        },
        ..Default::default()
    };

    let src = "type T = { bbb: number, aaa: number }\nlocal t = { bbb = 1, aaa = 2 }\nreturn t\n";
    let once = fmt_with(src, cfg.clone());

    assert_eq!(
        once,
        fmt_with(&once, cfg.clone()),
        "the second run moved something"
    );
    assert!(
        once.starts_with("type T = { aaa: number, bbb: number }"),
        "{once}"
    );
}

/*
`function_style` rewrites the declarations where the three spellings mean
one thing, and nowhere else. A dotted or method name has no local form,
and an anonymous function declares nothing.
*/
#[test]
fn the_function_style_leaves_the_forms_that_have_no_keyword() {
    use larvae::fmt::config::FunctionStyle;

    let cfg = |style| FmtConfig {
        function_style: style,
        ..Default::default()
    };

    let src = "local C = {}\nfunction plain()\n\treturn 1\nend\nfunction C.method()\n\treturn 2\nend\nfunction C:other()\n\treturn 3\nend\nlocal anon = function()\n\treturn 4\nend\nreturn { C, plain, anon }\n";

    let out = fmt_with(src, cfg(FunctionStyle::Local));

    assert!(out.contains("local function plain()"), "{out}");
    assert!(out.contains("function C.method()"), "{out}");
    assert!(out.contains("function C:other()"), "{out}");
    assert!(out.contains("local anon = function()"), "{out}");
    assert!(!out.contains("local function C"), "{out}");

    // And the other direction takes the keyword off.
    let back = fmt_with(&out, cfg(FunctionStyle::Global));

    assert!(back.contains("function plain()"), "{back}");
    assert!(!back.contains("local function plain"), "{back}");
}

/// `const` needs the proof: a name the file reassigns keeps what it had.
#[test]
fn the_const_style_refuses_a_reassigned_name() {
    let cfg = FmtConfig {
        function_style: larvae::fmt::config::FunctionStyle::Const,
        ..Default::default()
    };

    let out = fmt_with(
        "function safe()\n\treturn 1\nend\nfunction moved()\n\treturn 2\nend\nmoved = nil\nreturn { safe, moved }\n",
        cfg,
    );

    assert!(out.contains("const function safe()"), "{out}");
    assert!(out.contains("\nfunction moved()"), "{out}");
}

/*
A removed import leaves no gap. The line goes and the blank line the
author wrote below the block stays where it was.
*/
#[test]
fn a_removed_import_leaves_no_blank_line() {
    let cfg = FmtConfig {
        unused_imports: larvae::fmt::config::UnusedImports::Remove,
        ..Default::default()
    };

    let out = fmt_with(
        "local Used = require(\"./a\")\nlocal Dead = require(\"./b\")\nlocal Other = require(\"./c\")\n\nreturn { Used, Other }\n",
        cfg,
    );

    assert_eq!(
        out,
        "local Used = require(\"./a\")\nlocal Other = require(\"./c\")\n\nreturn { Used, Other }\n"
    );
}

// --- call chains ---------------------------------------------------------

fn chained(style: larvae::fmt::config::ChainStyle, min_calls: usize) -> FmtConfig {
    FmtConfig {
        call_chains: larvae::fmt::config::CallChains {
            style,
            min_calls,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// The default leaves every chain as the author wrote it.
#[test]
fn a_chain_keeps_its_line_by_default() {
    let src = "local a = map.new():some():other()\nreturn a\n";

    assert_eq!(fmt(src), src);
}

/// `method` keeps the base and its first call together, and breaks at the calls.
#[test]
fn the_method_style_breaks_at_each_call() {
    use larvae::fmt::config::ChainStyle;

    let out = fmt_with(
        "local a = map.new():some():some1():some2()\nreturn a\n",
        chained(ChainStyle::Method, 3),
    );

    assert_eq!(
        out,
        "local a = map.new()\n\t:some()\n\t:some1()\n\t:some2()\nreturn a\n"
    );
}

/// `full` breaks before every step, the base alone on its line.
#[test]
fn the_full_style_breaks_before_every_step() {
    use larvae::fmt::config::ChainStyle;

    let out = fmt_with(
        "local a = map.new():some():some1()\nreturn a\n",
        chained(ChainStyle::Full, 3),
    );

    assert_eq!(
        out,
        "local a = map\n\t.new()\n\t:some()\n\t:some1()\nreturn a\n"
    );
}

/*
A chain under the threshold stays on its line, and one that does not
fit opens whatever the threshold says.
*/
#[test]
fn the_threshold_and_the_width_both_open_a_chain() {
    use larvae::fmt::config::ChainStyle;

    // Two steps, and the threshold asks for three.
    let short = "local a = obj:one():two()\nreturn a\n";
    assert_eq!(fmt_with(short, chained(ChainStyle::Method, 3)), short);

    // The same chain opens where the threshold is two.
    assert_eq!(
        fmt_with(short, chained(ChainStyle::Method, 2)),
        "local a = obj:one()\n\t:two()\nreturn a\n"
    );

    // With no threshold, the width alone decides.
    let long = "local aRatherLongBindingName = someModule.new():aLongMethodNameHere():anotherLongMethodName():aThirdLongMethodName():plusMore():evenMore()\nreturn aRatherLongBindingName\n";
    let out = fmt_with(long, chained(ChainStyle::Method, 0));

    assert!(out.contains("\n\t:aLongMethodNameHere()"), "{out}");
    assert!(
        out.lines().all(|line| line.len() <= 120),
        "a line still runs past the width: {out}"
    );
}

/// A chain the option opens reads back the same way, so the output is stable.
#[test]
fn an_opened_chain_formats_to_itself() {
    use larvae::fmt::config::ChainStyle;

    let cfg = chained(ChainStyle::Full, 3);
    let once = fmt_with(
        "local a = map.new():some():some1()\nreturn a\n",
        cfg.clone(),
    );

    assert_eq!(once, fmt_with(&once, cfg), "the second run moved something");
}

/*
Only a call joins a chain. `a.b.c` is a name this reads through, and a
computed step ends the walk, because a bracket after a break reads as
an index of the line above it.
*/
#[test]
fn a_plain_index_is_not_a_chain() {
    use larvae::fmt::config::ChainStyle;

    for src in [
        "local a = one.two.three\nreturn a\n",
        "local a = obj:only()\nreturn a\n",
    ] {
        assert_eq!(fmt_with(src, chained(ChainStyle::Full, 2)), src, "{src}");
    }
}

/*
A chain the author already opened stays open.

This is the reported case. `min_calls` is three by default, and a chain of
two calls that fits the line collapsed onto it however the author had laid
it out, which read as the option doing nothing.
*/
#[test]
fn a_chain_the_author_broke_stays_broken() {
    use larvae::fmt::config::ChainStyle;

    let src = "replicator:set_reliable(entity, ids.player)\n\t:set_networked(entity)\n";

    assert_eq!(fmt_with(src, chained(ChainStyle::Method, 3)), src);
}

/// The same signal read at `full`, where the base stands alone.
#[test]
fn the_full_style_reads_the_authors_breaks_too() {
    use larvae::fmt::config::ChainStyle;

    let src = "local a = map\n\t.new()\n\t:some()\nreturn a\n";

    assert_eq!(fmt_with(src, chained(ChainStyle::Full, 3)), src);
}

/*
`method` holds the first step on the line of the base, so a break before
that one says nothing about the layout and the chain still collapses.
*/
#[test]
fn a_break_before_the_first_step_is_not_the_signal_under_method() {
    use larvae::fmt::config::ChainStyle;

    assert_eq!(
        fmt_with(
            "local a = map\n\t.new():some()\nreturn a\n",
            chained(ChainStyle::Method, 3)
        ),
        "local a = map.new():some()\nreturn a\n"
    );
}

/// A chain the author wrote on one line stays on it, as it always did.
#[test]
fn a_chain_written_flat_is_left_flat() {
    use larvae::fmt::config::ChainStyle;

    let src = "local a = obj:one():two()\nreturn a\n";

    assert_eq!(fmt_with(src, chained(ChainStyle::Method, 3)), src);
}

/// Off, width and `min_calls` decide alone, which is the older layout.
#[test]
fn preserve_breaks_off_collapses_the_chain_again() {
    use larvae::fmt::config::{CallChains, ChainStyle};

    let cfg = FmtConfig {
        call_chains: CallChains {
            style: ChainStyle::Method,
            min_calls: 3,
            preserve_breaks: false,
        },
        ..Default::default()
    };

    assert_eq!(
        fmt_with("local a = obj:one()\n\t:two()\nreturn a\n", cfg),
        "local a = obj:one():two()\nreturn a\n"
    );
}

/// `preserve` has no opened layout to keep, so it reads no breaks.
#[test]
fn the_preserve_style_still_puts_a_chain_on_one_line() {
    assert_eq!(
        fmt("local a = obj:one()\n\t:two()\nreturn a\n"),
        "local a = obj:one():two()\nreturn a\n"
    );
}

// --- the leading zero of a decimal ----------------------------------------

fn zero(mode: larvae::fmt::config::LeadingZero) -> FmtConfig {
    FmtConfig {
        leading_zero: mode,
        ..Default::default()
    }
}

/// The default writes the zero, and only where a fraction opens with the dot.
#[test]
fn a_fraction_takes_its_leading_zero_by_default() {
    let src = "local a = .5\nlocal b = -.25\nlocal c = .5e3\nlocal d = 0.\nlocal e = 0x10\nlocal f = 10.5\nlocal t = { [.5] = 1 }\nreturn { a, b, c, d, e, f, t }\n";
    let want = "local a = 0.5\nlocal b = -0.25\nlocal c = 0.5e3\nlocal d = 0.\nlocal e = 0x10\nlocal f = 10.5\nlocal t = { [0.5] = 1 }\nreturn { a, b, c, d, e, f, t }\n";

    assert_eq!(fmt(src), want);
}

/// `strip` takes the zero off, and leaves `0.` alone: `.` is not a number.
#[test]
fn strip_removes_the_leading_zero_where_a_fraction_follows() {
    use larvae::fmt::config::LeadingZero;

    let src = "local a = 0.5\nlocal b = -0.25\nlocal c = 0.5e3\nlocal d = 0.\nlocal e = 0x10\nlocal f = 10.5\nlocal g = 0\nreturn { a, b, c, d, e, f, g }\n";
    let want = "local a = .5\nlocal b = -.25\nlocal c = .5e3\nlocal d = 0.\nlocal e = 0x10\nlocal f = 10.5\nlocal g = 0\nreturn { a, b, c, d, e, f, g }\n";

    assert_eq!(fmt_with(src, zero(LeadingZero::Strip)), want);
}

/// `preserve` changes nothing, and each mode formats to itself.
#[test]
fn the_leading_zero_modes_are_stable() {
    use larvae::fmt::config::LeadingZero;

    let mixed = "local a = .5\nlocal b = 0.5\nreturn { a, b }\n";

    assert_eq!(fmt_with(mixed, zero(LeadingZero::Preserve)), mixed);

    for mode in [LeadingZero::Add, LeadingZero::Strip] {
        let once = fmt_with(mixed, zero(mode));

        assert_eq!(
            once,
            fmt_with(&once, zero(mode)),
            "{mode:?} moved on a second run"
        );
    }
}
