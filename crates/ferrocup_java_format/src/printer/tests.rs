use std::sync::Arc;

use ferrocup_config::FormatterSettings;
use ferrocup_java_parser::parse;
use ferrocup_java_version::JavaVersion;
use ferrocup_text::SourceText;
use proptest::prelude::*;

use ferrocup_java_syntax::SyntaxKind;

use super::*;
use crate::document::DocumentBuilder;
use crate::formatter::Formatter;
use crate::rewrites::{RewriteKind, made};
use crate::tokens::{Lexed, Role, is_comment, role};

type Builder<'t> = DocumentBuilder<'t, Lexed>;

pub(crate) const OPTIONS: PrintOptions = PrintOptions {
    indent_width: 2,
    line_width: 20,
    line_ending: "\n",
};

/// Prints what `rule` builds of `text`. It is given the indexes of the tokens that a document has
/// to hold. In both texts, `§` stands for a backslash and a `u`.
fn print_with(
    options: PrintOptions,
    text: &str,
    rule: impl FnOnce(&mut Builder<'_>, &[u32]),
) -> String {
    let tokens = Lexed::new(text);
    let mut builder = DocumentBuilder::new(&tokens);
    rule(&mut builder, &tokens.written());
    let document = builder.finish().unwrap();
    let printed = print(&document, &tokens, options).unwrap();
    printed.text().replace("\\u", "§")
}

fn printed(text: &str, rule: impl FnOnce(&mut Builder<'_>, &[u32])) -> String {
    print_with(OPTIONS, text, rule)
}

impl<T: ?Sized> Printer<'_, T> {
    /// Compares what the printer decides with a slow count, in every test here.
    pub(super) fn check(&self, fits: bool, elements: &[Element], index: usize) {
        assert_eq!(fits, self.fits_slowly(elements, index));
    }

    /// Whether the group or the item of a fill at `index` fits, worked out by walking over what
    /// would be on its line.
    fn fits_slowly(&self, elements: &[Element], index: usize) -> bool {
        let mut inside = containers_to_leave(elements, index);
        let is_item = matches!(elements[index], Element::Separator { .. });
        // A break that is always made leaves this group flat when it is in what hangs from its line.
        let is_spared = matches!(
            elements[index],
            Element::Group {
                forced: false,
                hanging: Some(_),
                ..
            }
        );
        let breaks_group = !is_item && !is_spared;
        let starts_line = self.place != Place::Text || self.breaks > 0;
        let mut column = match () {
            () if self.place == Place::FileStart => 0,
            () if self.breaks > 0 => u64::from(self.break_indent),
            () => self.column + self.ahead,
        };
        let mut at_start = starts_line;
        let mut space =
            self.space || matches!(elements[index], Element::Separator { soft: false, .. });
        // The containers that opened after `index`, and whether each has line elements of its own.
        let mut opened: Vec<bool> = Vec::new();
        for element in &elements[index + 1..] {
            let is_own = !opened.contains(&true);
            let (width, ends) = match element {
                Element::Token { width, .. } | Element::Made { width, .. } => (*width, false),
                Element::Copied { width, breaks, .. } => {
                    if *breaks && inside > 0 && breaks_group {
                        return false;
                    }
                    (*width, *breaks)
                }
                Element::Filled(_) => (FILLED_WIDTH, false),
                Element::TextBlock(_) => (TEXT_BLOCK_WIDTH, true),
                Element::Strings { strings, .. } => (u32::try_from(strings.width()).unwrap(), false),
                Element::HardLine | Element::BlankLine if inside > 0 && breaks_group => {
                    return false;
                }
                Element::HardLine | Element::BlankLine => break,
                Element::Separator { .. } if is_item && is_own => break,
                Element::Line | Element::SoftLine | Element::Separator { .. } if inside == 0 => {
                    break;
                }
                Element::Space | Element::Line | Element::Separator { soft: false, .. } => {
                    space = true;
                    continue;
                }
                Element::SoftLine
                | Element::Separator { soft: true, .. }
                // A line break is right before it.
                | Element::EmptyLineIfBroken { .. }
                | Element::EmptyLineIfFlat { .. }
                | Element::Escaped { .. } => {
                    continue;
                }
                Element::Group { .. }
                | Element::Rows { .. }
                | Element::Fill
                | Element::Hanging { .. } => {
                    opened.push(true);
                    continue;
                }
                Element::Indent(_) | Element::IndentIfBroken { .. } | Element::Rewrite { .. } => {
                    opened.push(false);
                    continue;
                }
                Element::End => {
                    if opened.pop().is_none() && inside > 0 {
                        inside -= 1;
                    }
                    continue;
                }
            };
            column += u64::from(width) + u64::from(space && !at_start);
            space = false;
            at_start = false;
            if ends {
                break;
            }
        }
        column <= u64::from(self.options.line_width)
    }
}

/// How many containers end before the line can break again: the group at `index`, or those from an item
/// of a fill to the fill.
fn containers_to_leave(elements: &[Element], index: usize) -> usize {
    if !matches!(elements[index], Element::Separator { .. }) {
        return 1;
    }
    let mut ended = 0;
    let mut inside = 0;
    for element in elements[..index].iter().rev() {
        match element {
            Element::End => ended += 1,
            Element::Group { .. }
            | Element::Rows { .. }
            | Element::Indent(_)
            | Element::IndentIfBroken { .. }
            | Element::Hanging { .. }
            | Element::Rewrite { .. }
                if ended > 0 =>
            {
                ended -= 1;
            }
            Element::Fill if ended > 0 => ended -= 1,
            Element::Indent(_) | Element::IndentIfBroken { .. } | Element::Rewrite { .. } => {
                inside += 1;
            }
            Element::Fill => {
                inside += 1;
                break;
            }
            _ => {}
        }
    }
    inside
}

/// Adds tokens one by one, with nothing between them.
fn add_all(builder: &mut Builder<'_>, tokens: &[u32]) {
    for &token in tokens {
        builder.token(token);
    }
}

/// Adds `f(a, b, c)` as a call is laid out: all on a line, or its arguments on one of their own, or
/// each on its own.
fn call(b: &mut Builder<'_>, t: &[u32]) {
    b.start_group();
    b.token(t[0]);
    b.token(t[1]);
    b.start_indent(IndentKind::Continuation);
    b.soft_line();
    b.start_group();
    for pair in t[2..t.len() - 1].chunks(2) {
        b.token(pair[0]);
        if let Some(comma) = pair.get(1) {
            b.token(*comma);
            b.line();
        }
    }
    b.end();
    b.end();
    b.token(t[t.len() - 1]);
    b.end();
}

#[test]
fn the_outermost_group_breaks_first() {
    // Twenty columns, and then one more.
    assert_eq!(
        printed("fffff(aaa,bbb,ccc)", call),
        "fffff(aaa, bbb, ccc)\n"
    );
    assert_eq!(
        printed("ffffff(aaa,bbb,ccc)", call),
        "ffffff(\n    aaa, bbb, ccc)\n"
    );
    assert_eq!(
        printed("ffffff(aaaaaa,bbb,ccc)", call),
        "ffffff(\n    aaaaaa,\n    bbb,\n    ccc)\n"
    );
}

#[test]
fn what_follows_a_group_on_its_line_has_to_fit_too() {
    let rule = |b: &mut Builder<'_>, t: &[u32]| {
        call(b, &t[..t.len() - 1]);
        b.token(t[t.len() - 1]);
    };
    assert_eq!(
        printed("ffff(aaa,bbb,ccc);", rule),
        "ffff(aaa, bbb, ccc);\n"
    );
    assert_eq!(
        printed("fffff(aaa,bbb,ccc);", rule),
        "fffff(\n    aaa, bbb, ccc);\n"
    );
}

/// Adds `f(x -> {b; c})`, with the lambda hanging from the line of the call.
fn hanging_block(b: &mut Builder<'_>, t: &[u32]) {
    let group = b.start_group();
    b.token(t[0]);
    b.token(t[1]);
    b.start_indent_if_broken(group);
    b.soft_line();
    b.start_hanging(true);
    b.token(t[2]);
    b.space();
    b.token(t[3]);
    b.space();
    b.end_first_line();
    b.token(t[4]);
    b.start_indent(IndentKind::Block);
    for pair in t[5..t.len() - 2].chunks(2) {
        b.hard_line();
        add_all(b, pair);
    }
    b.end();
    b.hard_line();
    b.token(t[t.len() - 2]);
    b.end();
    b.end();
    b.token(t[t.len() - 1]);
    b.end();
}

#[test]
fn what_hangs_goes_on_over_more_lines_after_a_flat_group() {
    // The first line has twenty columns, and then one more.
    assert_eq!(
        printed("fffffffffffff(x->{b;c;})", hanging_block),
        "fffffffffffff(x -> {\n  b;\n  c;\n})\n"
    );
    assert_eq!(
        printed("ffffffffffffff(x->{b;c;})", hanging_block),
        "ffffffffffffff(\n    x -> {\n      b;\n      c;\n    })\n"
    );
}

#[test]
fn what_hangs_is_indented_from_its_line_and_breaks_the_groups_further_out() {
    let rule = |b: &mut Builder<'_>, t: &[u32]| {
        b.start_group();
        b.token(t[0]);
        b.start_indent(IndentKind::Continuation);
        b.line();
        b.token(t[1]);
        b.space();
        // An indent that is not there for the line.
        b.start_indent(IndentKind::Continuation);
        hanging_block(b, &t[2..]);
        b.end();
        b.end();
        b.end();
    };
    assert_eq!(
        printed("a b f(x->{c;})", rule),
        "a\n    b f(x -> {\n      c;\n    })\n"
    );
}

/// Adds `f(x -> b(c, d))`, with the lambda hanging from the line of the call.
fn hanging_call(b: &mut Builder<'_>, t: &[u32], from_line: bool) {
    let group = b.start_group();
    b.token(t[0]);
    b.token(t[1]);
    b.start_indent_if_broken(group);
    b.soft_line();
    b.start_hanging(from_line);
    b.start_group();
    b.token(t[2]);
    b.space();
    b.token(t[3]);
    b.end_first_line();
    b.start_group();
    b.start_indent(IndentKind::Continuation);
    b.line();
    call(b, &t[4..t.len() - 1]);
    b.end();
    b.end();
    b.end();
    b.end();
    b.end();
    b.token(t[t.len() - 1]);
    b.end();
}

#[test]
fn what_hangs_stays_when_it_does_not_fit_on_a_line_of_its_own_either() {
    let rule = |b: &mut Builder<'_>, t: &[u32]| hanging_call(b, t, true);
    // It fits on its line, on a line of its own, and on neither.
    assert_eq!(
        printed("fffff(x->b(cc,dd))", rule),
        "fffff(\n    x -> b(cc, dd))\n"
    );
    assert_eq!(printed("f(x->b(ccc,ddd))", rule), "f(x -> b(ccc, ddd))\n");
    assert_eq!(
        printed("ff(x->bbb(ccc,ddd))", rule),
        "ff(x ->\n    bbb(ccc, ddd))\n"
    );
}

#[test]
fn what_hangs_and_is_not_indented_from_its_line_is_no_deeper_than_its_containers() {
    let rule = |b: &mut Builder<'_>, t: &[u32]| {
        b.start_indent(IndentKind::Continuation);
        hanging_call(b, t, false);
        b.end();
    };
    assert_eq!(
        printed("ff(x->bbb(ccc,ddd))", rule),
        "ff(x ->\n        bbb(\n            ccc,\n            ddd))\n"
    );
}

#[test]
fn a_line_that_cannot_break_is_too_long() {
    let name = "a".repeat(30);
    let rule = |b: &mut Builder<'_>, t: &[u32]| {
        b.start_group();
        add_all(b, t);
        b.end();
    };
    assert_eq!(printed(&name, rule), format!("{name}\n"));
}

#[test]
fn a_fill_breaks_only_where_the_next_item_does_not_fit() {
    let fill = |b: &mut Builder<'_>, t: &[u32]| {
        b.start_fill();
        b.start_indent(IndentKind::Continuation);
        b.token(t[0]);
        for &token in &t[1..t.len() - 1] {
            b.line();
            b.token(token);
        }
        b.end();
        b.end();
        b.token(t[t.len() - 1]);
    };
    assert_eq!(
        printed("aaaa bbbb cccc ddddd eeee ffff g ;", fill),
        "aaaa bbbb cccc ddddd\n    eeee ffff g;\n"
    );
    // The last item has the semicolon on its line.
    assert_eq!(
        printed("aaaa bbbb cccc dddd;", fill),
        "aaaa bbbb cccc dddd;\n"
    );
    assert_eq!(
        printed("aaaa bbbb cccc ddddd;", fill),
        "aaaa bbbb cccc\n    ddddd;\n"
    );
}

#[test]
fn a_fill_in_a_flat_group_does_not_break_and_soft_separators_print_nothing() {
    let rule = |b: &mut Builder<'_>, t: &[u32]| {
        b.start_group();
        b.start_fill();
        b.token(t[0]);
        b.soft_line();
        b.token(t[1]);
        b.line();
        b.token(t[2]);
        b.end();
        b.end();
    };
    assert_eq!(printed("a (b", rule), "a( b\n");
}

#[test]
fn what_depends_on_a_group_follows_it() {
    // `a b` in a group, then a group that is broken with it, and an indent that is there with it.
    let rule = |b: &mut Builder<'_>, t: &[u32]| {
        let first = b.start_group();
        b.token(t[0]);
        b.line();
        b.token(t[1]);
        b.end();
        b.start_group_breaking_with(first);
        b.line();
        b.token(t[2]);
        b.end();
        b.start_indent_if_broken(first);
        b.hard_line();
        b.token(t[3]);
        b.end();
    };
    assert_eq!(printed("a b c d", rule), "a b c\nd\n");
    let long = "aaaaaaaaaaaa bbbbbbbbbbbb c d";
    assert_eq!(
        printed(long, rule),
        "aaaaaaaaaaaa\nbbbbbbbbbbbb\nc\n    d\n"
    );
}

/// Adds rows of two tokens each, between two others.
fn rows(b: &mut Builder<'_>, t: &[u32]) {
    b.token(t[0]);
    b.start_indent(IndentKind::Block);
    b.hard_line();
    let rows = b.start_rows();
    for (index, row) in t[1..t.len() - 1].chunks(2).enumerate() {
        if index > 0 {
            b.hard_line();
        }
        b.start_row(rows);
        b.token(row[0]);
        b.line();
        b.token(row[1]);
        b.end();
    }
    b.end();
    b.end();
    b.hard_line();
    b.token(t[t.len() - 1]);
}

#[test]
fn rows_are_flat_when_each_fits() {
    // The widest has twenty columns, and then one more. It breaks the rows before it too.
    let narrow = format!("(a b c {} d e)", "f".repeat(16));
    assert_eq!(
        printed(&narrow, rows),
        format!("(\n  a b\n  c {}\n  d e\n)\n", "f".repeat(16))
    );
    let wide = format!("(a b c {} d e)", "f".repeat(17));
    assert_eq!(
        printed(&wide, rows),
        format!("(\n  a\n  b\n  c\n  {}\n  d\n  e\n)\n", "f".repeat(17))
    );
}

#[test]
fn what_is_beside_a_row_is_measured_on_its_own_line() {
    // The comment and the row after it have twenty columns, and then one more.
    let rule = |b: &mut Builder<'_>, t: &[u32]| {
        let rows = b.start_rows();
        for (index, row) in t.chunks(3).enumerate() {
            if index > 0 {
                b.hard_line();
            }
            b.token(row[0]);
            b.space();
            b.start_row(rows);
            b.token(row[1]);
            b.line();
            b.token(row[2]);
            b.end();
        }
        b.end();
    };
    let fits = "/*a*/ bbbbbbb cccccc /*d*/ e f";
    assert_eq!(printed(fits, rule), "/*a*/ bbbbbbb cccccc\n/*d*/ e f\n");
    assert_eq!(
        printed("/*d*/ e f /*a*/ bbbbbbb ccccccc", rule),
        "/*d*/ e\nf\n/*a*/ bbbbbbb\nccccccc\n"
    );
}

/// A line of rows in a test: the width of a comment before the row, those of its items, and that of a
/// comment after it. A comment of width nothing is not there.
type RowOfTest = (usize, Vec<usize>, usize);

proptest! {
    /// Rows are printed as a plain count of each line says.
    #[test]
    fn rows_are_split_when_a_line_of_them_is_too_wide(
        all in prop::collection::vec(
            (0_usize..6, prop::collection::vec(1_usize..9, 1..4), 0_usize..6),
            1..5,
        ),
    ) {
        let comment = |width: usize| format!("/*{}*/", "c".repeat(width));
        let text: Vec<String> = all.iter().map(|(before, items, after)| {
            let mut words = Vec::new();
            words.extend((*before > 0).then(|| comment(*before)));
            words.extend(items.iter().map(|&width| "a".repeat(width)));
            words.extend((*after > 0).then(|| comment(*after)));
            words.join(" ")
        }).collect();
        let is_split = text.iter().any(|line| line.len() > usize::from(OPTIONS.line_width));
        let expected: String = all.iter().zip(&text).map(|((before, items, after), line)| {
            if !is_split {
                return format!("{line}\n");
            }
            let items: Vec<_> = items.iter().map(|&width| "a".repeat(width)).collect();
            let mut words = Vec::new();
            words.extend((*before > 0).then(|| comment(*before)));
            words.push(items.join("\n"));
            words.extend((*after > 0).then(|| comment(*after)));
            words.join(" ") + "\n"
        }).collect();
        let rule = |b: &mut Builder<'_>, t: &[u32]| add_rows(b, t, &all);
        prop_assert_eq!(printed(&text.join("\n"), rule), expected);
    }
}

fn add_rows(b: &mut Builder<'_>, t: &[u32], all: &[RowOfTest]) {
    let mut tokens = t.iter().copied();
    let rows = b.start_rows();
    for (index, (before, items, after)) in all.iter().enumerate() {
        if index > 0 {
            b.hard_line();
        }
        if *before > 0 {
            b.token(tokens.next().unwrap());
            b.space();
        }
        b.start_row(rows);
        for item in 0..items.len() {
            if item > 0 {
                b.line();
            }
            b.token(tokens.next().unwrap());
        }
        b.end();
        if *after > 0 {
            b.space();
            b.token(tokens.next().unwrap());
        }
    }
    b.end();
}

#[test]
fn a_comment_of_several_lines_in_a_row_breaks_all_of_them() {
    let print = |text, all: &[RowOfTest]| printed(text, |b, t| add_rows(b, t, all));
    let inside = [(0, vec![1, 1], 0), (0, vec![1, 1, 1], 0)];
    assert_eq!(print("a b d /*c\n*/ e", &inside), "a\nb\nd\n/*c\n */\ne\n");
    let after = [(0, vec![1, 1], 1), (0, vec![1, 1], 0)];
    assert_eq!(print("a b /*c\n*/ d e", &after), "a b /*c\n     */\nd e\n");
}

#[test]
fn a_break_in_a_row_breaks_all_of_them_and_one_between_two_does_not() {
    let rule = |breaks: bool| {
        move |b: &mut Builder<'_>, t: &[u32]| {
            let rows = b.start_rows();
            b.start_row(rows);
            b.token(t[0]);
            b.line();
            b.token(t[1]);
            b.end();
            b.hard_line();
            b.start_row(rows);
            b.token(t[2]);
            if breaks {
                b.hard_line();
            }
            b.token(t[3]);
            b.end();
            b.end();
        }
    };
    assert_eq!(printed("a b c;", rule(false)), "a b\nc;\n");
    assert_eq!(printed("a b c;", rule(true)), "a\nb\nc\n;\n");
}

#[test]
fn a_group_decides_about_the_empty_lines_around_it() {
    let rule = |b: &mut Builder<'_>, t: &[u32]| {
        b.token(t[0]);
        let before = b.empty_line_if_next_broken();
        b.token(t[1]);
        b.space();
        let group = b.start_group();
        b.set_group(before, group);
        b.token(t[2]);
        b.line();
        b.token(t[3]);
        b.end();
        b.empty_line_if_broken(group);
        b.token(t[4]);
    };
    let fits = "a\n/*b*/ cccccccccc ddd\ne\n";
    assert_eq!(printed(fits, rule), fits);
    // The comment before the group counts.
    assert_eq!(
        printed("a /*b*/ cccccccccc dddd e", rule),
        "a\n\n/*b*/ cccccccccc\ndddd\n\ne\n"
    );
    // What counts of a comment of several lines is where its last line is written.
    for (comment, moved, fits) in [
        ("/*b\n* c */", "/*b\n * c */", "ccccc dddddd"),
        ("/*b\n     c\n      d */", "/*b\nc\n d */", "ccccccc dddddd"),
    ] {
        for (last, is_broken) in [(fits.to_owned(), false), (format!("{fits}d"), true)] {
            let result = printed(&format!("a {comment} {last} e"), rule);
            let empty = if is_broken { "\n" } else { "" };
            let last = if is_broken {
                last.replace(' ', "\n")
            } else {
                last.clone()
            };
            assert_eq!(result, format!("a\n{empty}{moved} {last}\n{empty}e\n"));
        }
    }
}

#[test]
fn an_indent_is_steps_of_the_options_width() {
    let rule = |b: &mut Builder<'_>, t: &[u32]| {
        b.token(t[0]);
        b.start_indent(IndentKind::Block);
        b.hard_line();
        b.token(t[1]);
        b.start_indent(IndentKind::Continuation);
        b.hard_line();
        b.token(t[2]);
        b.end();
        b.end();
        b.blank_line();
        b.token(t[3]);
    };
    assert_eq!(printed("a b c d", rule), "a\n  b\n      c\n\nd\n");
    let options = PrintOptions {
        indent_width: 3,
        line_ending: "\r\n",
        ..OPTIONS
    };
    assert_eq!(
        print_with(options, "a b c d", rule),
        "a\r\n   b\r\n         c\r\n\r\nd\r\n"
    );
}

#[test]
fn whitespace_that_meets_is_merged_and_none_is_at_an_end() {
    let text = printed("a b", |b, t| {
        b.blank_line();
        b.space();
        b.token(t[0]);
        b.space();
        b.hard_line();
        b.blank_line();
        b.hard_line();
        b.space();
        b.token(t[1]);
        b.space();
        b.blank_line();
    });
    assert_eq!(text, "a\n\nb\n");
    // A file with no text is one line ending, unless it is empty.
    assert_eq!(printed("  \n", |b, _| b.blank_line()), "\n");
    assert_eq!(printed("", |b, _| b.blank_line()), "");
    // What is asked for before the first text is forgotten.
    let text = printed("a b", |b, t| {
        b.blank_line();
        b.space();
        add_all(b, t);
    });
    assert_eq!(text, "a b\n");
    let text = printed("§0020a b", |b, t| {
        b.hard_line();
        b.token(t[0]);
        b.hard_line();
        add_all(b, &t[1..]);
    });
    assert_eq!(text, "§0020a b\n");
    assert_eq!(printed("", |_, _| {}), "");
}

#[test]
fn text_never_follows_a_line_comment_on_its_line() {
    // The builder adds the break. The printer has its own, so this takes it out.
    let tokens = Lexed::new("//b\nc");
    let mut builder = DocumentBuilder::new(&tokens);
    builder.token(0);
    builder.token(2);
    let mut document = builder.finish().unwrap();
    document
        .elements
        .retain(|element| *element != Element::HardLine);
    let printed = print(&document, &tokens, OPTIONS).unwrap();
    assert_eq!(printed.text(), "//b\nc\n");
}

#[test]
fn texts_that_could_run_together_get_a_space() {
    for (text, expected) in [
        ("int a", "int a\n"),
        ("a 1", "a 1\n"),
        ("a é", "a é\n"),
        ("1 .a", "1 .a\n"),
        ("1 a", "1 a\n"),
        ("1. f", "1. f\n"),
        (".5 a", ".5 a\n"),
        (". 5", ". 5\n"),
        (". .", ". .\n"),
        ("$ a", "$ a\n"),
        ("a $", "a $\n"),
        ("a\u{1} b", "a\u{1} b\n"),
        ("a\u{7F} b", "a\u{7F} b\n"),
        ("- -", "- -\n"),
        ("+ ++", "+ ++\n"),
        ("& &", "& &\n"),
        ("| |", "| |\n"),
        ("< <", "< <\n"),
        (": :", ": :\n"),
        ("/ /", "/ /\n"),
        ("/ /*a*/", "/ /*a*/\n"),
        ("- >", "- >\n"),
        ("> =", "> =\n"),
        ("! =", "! =\n"),
        ("+ =", "+ =\n"),
        ("* =", "* =\n"),
        ("% =", "% =\n"),
        ("a\u{E} b", "a\u{E} b\n"),
        ("^ =", "^ =\n"),
        ("\"\" \"a\"", "\"\" \"a\"\n"),
        ("'a' 'b'", "'a' 'b'\n"),
        ("§0061 b", "§0061 b\n"),
        ("a §0062", "a §0062\n"),
        ("§00311 .a", "§00311 .a\n"),
        // These cannot, so nothing is written.
        ("a ;", "a;\n"),
        ("a .b", "a.b\n"),
        ("a (", "a(\n"),
        (") {", "){\n"),
        ("a \"b\"", "a\"b\"\n"),
        ("< ? , ? > >", "<?,?>>\n"),
        ("! ! a", "!!a\n"),
        ("- !", "-!\n"),
        ("/*a*/ /*b*/", "/*a*//*b*/\n"),
        ("/*a*/ /", "/*a*//\n"),
        // These were together in the file, and are read as they were there.
        ("a>>b", "a>>b\n"),
        ("a.1", "a.1\n"),
    ] {
        assert_eq!(printed(text, add_all), expected);
    }
}

#[test]
fn text_that_is_made_does_not_run_into_what_is_around_it() {
    let text = printed("return 1l return", |b, t| {
        b.token(t[0]);
        b.start_rewrite(RewriteKind::LongSuffix, t[1]..t[1] + 1);
        b.made(made("1L"));
        b.end();
        b.token(t[2]);
    });
    assert_eq!(text, "return 1L return\n");
    // Its width counts for what is after it, which is one column too wide here, and then fits.
    let after = |text: &str| {
        printed(text, |b, t| {
            b.start_rewrite(RewriteKind::LongSuffix, t[0]..t[0] + 1);
            b.made(made("1L"));
            b.end();
            b.start_group();
            b.line();
            b.token(t[1]);
            b.end();
        })
    };
    assert_eq!(after("1l aaaaaaaaaaaaaaaaaa"), "1L\naaaaaaaaaaaaaaaaaa\n");
    assert_eq!(after("1l aaaaaaaaaaaaaaaaa"), "1L aaaaaaaaaaaaaaaaa\n");
    // The parentheses that are removed kept two words apart.
    let text = printed("return(a)->", |b, t| {
        b.token(t[0]);
        b.start_rewrite(RewriteKind::LambdaParentheses, t[1]..t[3] + 1);
        b.token(t[2]);
        b.end();
        b.token(t[4]);
    });
    assert_eq!(text, "return a->\n");
}

#[test]
fn the_last_token_of_copied_text_can_run_into_the_next() {
    let rule = |b: &mut Builder<'_>, t: &[u32]| {
        b.copy(t[0]..t[t.len() - 3] + 1);
        add_all(b, &t[t.len() - 2..]);
    };
    // The last token is the number, and then it is not.
    assert_eq!(printed("x + 1 .a", rule), "x + 1 .a\n");
    assert_eq!(printed("1 + x .a", rule), "1 + x.a\n");
}

#[test]
fn a_space_that_is_there_already_is_not_counted_twice() {
    let befores: [fn(&mut Builder<'_>); 2] = [|b| b.space(), |b| b.line()];
    for before in befores {
        let text = printed("aaaa bbbbbbbbbbbbbbb", |b, t| {
            b.start_fill();
            b.token(t[0]);
            before(b);
            b.line();
            b.token(t[1]);
            b.end();
        });
        assert_eq!(text, "aaaa bbbbbbbbbbbbbbb\n");
    }
}

#[test]
fn a_space_that_starts_a_group_has_no_width_after_a_break() {
    let text = printed("aaaa bbbb ccccccccccccccc", |b, t| {
        b.token(t[0]);
        b.soft_line();
        b.start_group();
        b.start_group();
        b.space();
        b.token(t[1]);
        b.line();
        b.token(t[2]);
        b.end();
        b.end();
    });
    assert_eq!(text, "aaaa\nbbbb ccccccccccccccc\n");
}

/// Copies a file whole, a name before it.
fn copied(text: &str, ending: &'static str) -> String {
    let options = PrintOptions {
        line_ending: ending,
        ..OPTIONS
    };
    print_with(options, text, |b, t| b.copy(t[0]..t[t.len() - 1] + 1))
}

#[test]
fn copied_text_gets_the_line_ending_and_is_otherwise_as_it_was() {
    let text = "a  \n\tb\r\n\r c /* \r\n d */";
    assert_eq!(copied(text, "\n"), "a  \n\tb\n\n c /* \n d */\n");
    assert_eq!(copied(text, "\r"), "a  \r\tb\r\r c /* \r d */\r");
    // An escaped line terminator stays, and one that is half an escape is replaced whole.
    assert_eq!(copied("a§000ab", "\r\n"), "a§000ab\r\n");
    assert_eq!(copied("a§000d\nb\r§000ac", "\r\n"), "a\r\nb\r\nc\r\n");
    assert_eq!(
        copied("\"\"\"\ra§000d\n\"\"\"", "\n"),
        "\"\"\"\na\n\"\"\"\n"
    );
}

#[test]
fn the_text_after_copied_text_is_measured_from_its_last_line() {
    let rule = |b: &mut Builder<'_>, t: &[u32]| {
        b.copy(t[0]..t[1] + 1);
        b.start_group();
        b.line();
        b.token(t[2]);
        b.end();
    };
    let text = printed("aaaaaaaaaaaaaaaaaaaa\nb cccccccccccccccccc", rule);
    assert_eq!(text, "aaaaaaaaaaaaaaaaaaaa\nb cccccccccccccccccc\n");
    let text = printed("a\nbbbbbbbbbbbbbbbbbbb cc", rule);
    assert_eq!(text, "a\nbbbbbbbbbbbbbbbbbbb\ncc\n");
}

/// Prints a block comment as the first text of a block.
fn moved(text: &str) -> String {
    printed(&format!("{{\n{text}}}"), |b, t| {
        b.token(t[0]);
        b.start_indent(IndentKind::Block);
        b.hard_line();
        b.token(t[1]);
        b.end();
        b.hard_line();
        b.token(t[2]);
    })
}

#[test]
fn a_moved_comment_starts_where_it_is_and_ends_the_line_it_is_on() {
    // It is after other text, and what follows it is after its last line.
    let after = |text: &str| {
        printed(text, |b, t| {
            b.token(t[0]);
            b.space();
            b.token(t[1]);
            b.start_group();
            b.line();
            b.token(t[2]);
            b.end();
        })
    };
    assert_eq!(after("aa /* b\n* c */ d"), "aa /* b\n    * c */ d\n");
    // The last line is eight columns, so that eleven more fit after a space.
    assert_eq!(
        after("aa /*\n* */ ddddddddddd"),
        "aa /*\n    * */ ddddddddddd\n"
    );
    assert_eq!(
        after("aa /*\n* */ dddddddddddd"),
        "aa /*\n    * */\ndddddddddddd\n"
    );
    // Without stars, the later lines stay where they are.
    assert_eq!(after("aa   /* b\n c\nd */ d"), "aa /* b\n c\nd */ d\n");
    let native = "aa /*-{\n\t\tb\n\t}-*/ d\n";
    assert_eq!(after(native), native);
}

#[test]
fn a_moved_comment_with_an_escaped_line_feed_stays_where_it_is() {
    let options = PrintOptions {
        line_ending: "\r",
        ..OPTIONS
    };
    let first = print_with(options, "/* a\n§000ab\n x */", add_all);
    assert_eq!(first, "/* a\r §000ab\r  x */\r");
    assert_eq!(print_with(options, &first, add_all), first);
    // The lines after other text do not move, and get the space as well.
    let text = print_with(options, "aa /* a\n§000ab\n x */", |b, t| {
        b.token(t[0]);
        b.space();
        b.token(t[1]);
    });
    assert_eq!(text, "aa /* a\r §000ab\r  x */\r");
}

#[test]
fn a_space_after_a_group_counts_when_the_group_starts_a_line() {
    let text = printed("x aaaa bbbbbbbbbbbbb cc", |b, t| {
        b.token(t[0]);
        b.hard_line();
        b.start_group();
        b.token(t[1]);
        b.line();
        b.token(t[2]);
        b.end();
        b.space();
        b.token(t[3]);
    });
    // On one line, it would be twenty-one columns.
    assert_eq!(text, "x\naaaa\nbbbbbbbbbbbbb cc\n");
}

#[test]
fn a_control_character_that_ends_the_file_is_left_off() {
    for text in ["a; §001a", "a;\u{1A}"] {
        assert_eq!(printed(text, add_all), "a;\n");
    }
}

/// The first ones are cases of the comparison with the reference formatter.
#[test]
fn the_later_lines_of_a_block_comment_move_with_it() {
    for (text, expected) in [
        ("/* a\n* b\n      * c\n*/", "/* a\n   * b\n   * c\n   */"),
        (
            "/* a\n      b\n        c \n    */",
            "/* a\n    b\n      c\n  */",
        ),
        ("/* a\n  \n  * b\n  */", "/* a\n\n  * b\n  */"),
        // Whitespace past what is taken off stays as it is.
        // A blank line has fewer spaces than any other.
        ("/* a\n \n  b\n   c */", "/* a\n\n  b\n   c */"),
        ("/* a\n\tb\n\t\tc */", "/* a\n  b\n  \tc */"),
        // A documentation comment without all of its stars moves as one block.
        ("/** a\n * b\n c */", "/** a\n   * b\n   c */"),
        ("  /** a\n   * b\n c */", "/** a\n   * b\n c */"),
        ("    /** a\n     * b\n   c */", "/** a\n   * b\n c */"),
        ("     /** a\n * b\nc */", "/** a\n * b\nc */"),
        ("  /** a\n\n   * b */", "/** a\n\n   * b */"),
        ("  /** a\n\t\tb\n   c */", "/** a\n\t\tb\n   c */"),
        // The second half of the line terminator before it is an escape, which is in no column.
        ("\r§000a/** a\n   b\n c */", "/** a\n     b\n   c */"),
        ("\r§000a  /** a\n   b\n c */", "/** a\n   b\n c */"),
    ] {
        assert_eq!(moved(text), format!("{{\n  {expected}\n}}\n"));
    }
}

#[test]
fn whitespace_that_is_an_escape_is_right_after_the_text_before_it() {
    let spaced = |text: &str| {
        printed(text, |b, t| {
            for &token in t {
                b.token(token);
                b.space();
            }
        })
    };
    // The plain spaces around it are layout.
    assert_eq!(spaced("a  §0020  b"), "a§0020 b\n");
    assert_eq!(spaced("a§0020 §0009b"), "a§0020 §0009 b\n");
    assert_eq!(spaced("§0020a"), "§0020a\n");
    assert_eq!(spaced("a§000ab"), "a§000a b\n");
    assert_eq!(spaced("a §0020"), "a§0020\n");
    // Two that a line ending keeps apart stay two.
    assert_eq!(spaced("a§0020\n§0020 b"), "a§0020\n§0020b\n");
    // A break before it and one after it are merged.
    let broken = |breaks: [fn(&mut Builder<'_>); 2]| {
        printed("//a\n§0020b", |b, t| {
            b.token(t[0]);
            breaks[0](b);
            b.token(t[1]);
            breaks[1](b);
            b.token(t[2]);
        })
    };
    let (hard, blank) = (
        |b: &mut Builder<'_>| b.hard_line(),
        |b: &mut Builder<'_>| b.blank_line(),
    );
    assert_eq!(broken([hard, hard]), "//a\n§0020b\n");
    assert_eq!(broken([blank, hard]), "//a\n\n§0020b\n");
    // An empty line is whole after it, so that a formatter that reads the result finds it there.
    assert_eq!(broken([hard, blank]), "//a\n§0020\n\nb\n");
    // Two that start a file, on lines of their own, leave the first text at the start of its line.
    let text = printed("§0020\n§0020aaaaaaaa bbbbbbbbbbb", |b, t| {
        b.start_indent(IndentKind::Continuation);
        b.hard_line();
        b.token(t[0]);
        b.token(t[1]);
        b.start_group();
        b.token(t[2]);
        b.line();
        b.token(t[3]);
        b.end();
        b.end();
    });
    assert_eq!(text, "§0020\n§0020aaaaaaaa bbbbbbbbbbb\n");
    // A space or a flat line right after one that starts a line prints nothing, and has no width.
    let text = printed("//a\n§0020bbbbbbbb ccccccccccc", |b, t| {
        b.token(t[0]);
        b.token(t[1]);
        b.start_group();
        b.space();
        b.token(t[2]);
        b.line();
        b.token(t[3]);
        b.end();
    });
    assert_eq!(text, "//a\n§0020bbbbbbbb ccccccccccc\n");
    // At the start of a line, the text after it is at the start too.
    assert_eq!(spaced("//a\n§0020b"), "//a\n§0020b\n");
    // It is whitespace, so nothing runs together over it.
    assert_eq!(printed("a§0020b", add_all), "a§0020b\n");
}

#[test]
fn an_escape_after_a_line_comment_is_on_the_line_it_belongs_to() {
    assert_eq!(printed("//a§000ab", add_all), "//a§000a\nb\n");
    // It stays with its comment when a container starts between the two.
    let text = printed("//a §000ab", |b, t| {
        b.token(t[0]);
        b.start_group();
        add_all(b, &t[1..]);
        b.end();
    });
    assert_eq!(text, "//a §000a\nb\n");
    assert_eq!(printed("//a\\ §000ab", add_all), "//a\\ §000a\nb\n");
    assert_eq!(printed("//a\\\n§0020b", add_all), "//a\\\n§0020b\n");
    assert_eq!(printed("//a\\\n§000ab", add_all), "//a\\\n§000ab\n");
    // Also when the comment is written by a rewrite.
    let text = printed("//a§000ab", |b, t| {
        b.start_rewrite(RewriteKind::LineCommentSpace, 0..1);
        b.made(made("// a"));
        b.end();
        add_all(b, &t[1..]);
    });
    assert_eq!(text, "// a§000a\nb\n");
}

#[test]
fn two_halves_of_a_line_terminator_never_meet() {
    // The escape stays a line terminator of its own.
    assert_eq!(printed("//a§000d b", add_all), "//a§000d \nb\n");
    assert_eq!(printed("a§000d §000Ab", add_all), "a§000d §000Ab\n");
    assert_eq!(printed("a§uu000D", add_all), "a§uu000D \n");
    assert_eq!(copied("a§000d \nb", "\n"), "a§000d \nb\n");
    assert_eq!(copied("a§000d\r\nb", "\n"), "a§000d \nb\n");
    assert_eq!(copied("a\n§000ab", "\r"), "a\r §000ab\r");
    assert_eq!(copied("a§000d\r\nb", "\r\n"), "a§000d\r\nb\r\n");
    assert_eq!(moved("/* a§000d \n  b */"), "{\n  /* a§000d \n  b */\n}\n");
    // The escape is of a backslash, and the one after it starts another.
    let text = "\"\"\"\n x§005c\\§000d\r\n y\"\"\"";
    let expected = "\"\"\"\n x§005c\\§000d \n y\"\"\"\n";
    assert_eq!(copied(text, "\n"), expected);
    // Here the backslash is escaped, so there is no carriage return.
    assert_eq!(
        copied("\"\\\\§000d\"/*\\§000d\n*/", "\n"),
        "\"\\\\§000d\"/*\\§000d\n*/\n"
    );
}

#[test]
fn a_result_that_is_too_large_is_refused() {
    let tokens = Lexed::new("a b");
    let mut builder = DocumentBuilder::new(&tokens);
    builder.token(0);
    builder.start_indent(IndentKind::Continuation);
    builder.hard_line();
    builder.token(2);
    builder.end();
    let document = builder.finish().unwrap();
    let up_to = |most| print_up_to(&document, &tokens, OPTIONS, most);
    let text = "a\n    b\n";
    assert_eq!(up_to(text.len()).unwrap().text(), text);
    for most in 0..text.len() {
        assert_eq!(up_to(most), Err(TooLarge), "{most}");
    }
}

#[test]
fn the_work_grows_with_the_document_and_no_faster() {
    let steps = |size: usize| {
        let tokens = Lexed::new(&"a ".repeat(size));
        let mut builder = DocumentBuilder::new(&tokens);
        for token in tokens.written() {
            builder.start_group();
            builder.start_fill();
            builder.token(token);
            builder.line();
        }
        for _ in 0..size * 2 {
            builder.end();
        }
        let document = builder.finish().unwrap();
        crate::work::of(|| drop(print(&document, &tokens, OPTIONS)))
    };
    let (small, large) = (steps(100), steps(1000));
    assert!(large < small * 11, "{small} steps, and then {large}");
}

/// A call to a builder that a random rule makes before each token.
#[derive(Clone, Debug)]
pub(crate) enum Call {
    Space,
    Line,
    SoftLine,
    HardLine,
    BlankLine,
    Group,
    /// A group that is broken with one before it, by its number.
    GroupWith(usize),
    Indent(IndentKind),
    IndentIfBroken(usize),
    EmptyLineIfBroken(usize),
    EmptyLineIfFlat(usize),
    /// An empty line that the next group decides about.
    EmptyLineIfNextBroken,
    Fill,
    Rows,
    /// One of the rows of such a container before it, or of a group, by its number.
    Row(usize),
    /// What hangs from the line of a group, and whether it is indented from that.
    Hanging(bool),
    EndFirstLine,
    End,
}

pub(crate) fn any_call() -> impl Strategy<Value = Call> {
    prop_oneof![
        Just(Call::Space),
        Just(Call::Line),
        Just(Call::SoftLine),
        Just(Call::HardLine),
        Just(Call::BlankLine),
        Just(Call::Group),
        (0..4_usize).prop_map(Call::GroupWith),
        (0..4_usize).prop_map(Call::IndentIfBroken),
        (0..4_usize).prop_map(Call::EmptyLineIfBroken),
        (0..4_usize).prop_map(Call::EmptyLineIfFlat),
        Just(Call::EmptyLineIfNextBroken),
        Just(Call::Indent(IndentKind::Block)),
        Just(Call::Indent(IndentKind::Continuation)),
        Just(Call::Fill),
        Just(Call::Rows),
        (0..4_usize).prop_map(Call::Row),
        any::<bool>().prop_map(Call::Hanging),
        Just(Call::EndFirstLine),
        Just(Call::End),
    ]
}

/// Texts that do not go well together, whitespace among them. `§` is a backslash and a `u`.
pub(crate) fn any_text() -> impl Strategy<Value = String> {
    let part = prop::sample::select(vec![
        "a",
        "int",
        "1",
        "1.",
        ".5",
        "1l",
        ".",
        "+",
        "-",
        "/",
        "*",
        ">",
        "=",
        "&",
        "(",
        ";",
        "\"\"",
        "\"b\"",
        "'c'",
        "\"\"\"\n  d \n\"\"\"",
        "§0061",
        "//e",
        "//e \\ ",
        "//§0020",
        "// f\\",
        "/*g*/",
        "/* h \n\t i\n*/",
        "/*\n * j§000d \r\n*/",
        "/**k\r  l*/",
        "@",
        "é",
        "a\u{1}",
        "a\u{7F}",
        "§0031",
        "\"\"\"\n x§005c\\§000d\r\n y\"\"\"",
        "/* a\n§000ab\n x */",
        "\n§001a",
        " ",
        "\t",
        "\n",
        "\r",
        "\r\n",
        "§0020",
        "§000a",
        "§000d",
        " §0009 ",
        "\n",
    ]);
    // Short tokens that break nothing, so that more lines are just as long as they may be.
    let short = prop::sample::select(vec!["a", "bb", ";", "(", "1l", "/*c*/", " ", " "]);
    let concat = |parts: Vec<&str>| parts.concat();
    prop_oneof![
        3 => prop::collection::vec(part, 0..24).prop_map(concat),
        1 => prop::collection::vec(short, 0..24).prop_map(concat),
    ]
}

/// The tokens that a text holds, without what formatting may change in them: line endings,
/// whitespace at the ends of the lines of a comment, and whitespace that ends a line of a text
/// block, or is all of it, also when an escape ends the line.
fn contents(tokens: &Lexed) -> Vec<(SyntaxKind, String)> {
    let written = tokens.written().into_iter().map(|token| {
        let kind = tokens.kind(token).unwrap();
        let lines = lines(tokens.text(), tokens.range(token).unwrap());
        let lines = lines.iter().map(|line| {
            let line = tokens.text().as_str().get(line.to_usize()).unwrap();
            if kind == SyntaxKind::TextBlock {
                line.trim_end().replace(" \\u000a", "\\u000a")
            } else if is_comment(kind) || role(tokens, token) == Role::Escaped {
                line.trim().to_owned()
            } else {
                line.to_owned()
            }
        });
        (kind, lines.collect::<Vec<_>>().join("\n"))
    });
    written.collect()
}

/// Prints a document with random calls before each token. With `rewrites`, each semicolon is taken
/// away and each `long` literal gets another suffix.
pub(crate) fn run(
    tokens: &Lexed,
    calls: &[Vec<Call>],
    options: PrintOptions,
    rewrites: bool,
) -> Printed {
    let mut b = DocumentBuilder::new(tokens);
    let mut open = 0;
    let mut groups = Vec::new();
    let mut lines = Vec::new();
    for (token, calls) in tokens.written().into_iter().zip(calls.iter().cycle()) {
        for call in calls {
            match call {
                Call::Space => b.space(),
                Call::Line => b.line(),
                Call::SoftLine => b.soft_line(),
                Call::HardLine => b.hard_line(),
                Call::BlankLine => b.blank_line(),
                Call::Group => groups.push(b.start_group()),
                Call::GroupWith(_)
                | Call::Row(_)
                | Call::IndentIfBroken(_)
                | Call::EmptyLineIfBroken(_)
                | Call::EmptyLineIfFlat(_)
                    if groups.is_empty() =>
                {
                    continue;
                }
                Call::EmptyLineIfBroken(group) => {
                    b.empty_line_if_broken(groups[group % groups.len()]);
                }
                Call::EmptyLineIfFlat(group) => {
                    b.empty_line_if_flat(groups[group % groups.len()]);
                }
                Call::EmptyLineIfNextBroken => lines.push(b.empty_line_if_next_broken()),
                Call::GroupWith(group) => {
                    groups.push(b.start_group_breaking_with(groups[group % groups.len()]));
                }
                Call::IndentIfBroken(group) => {
                    b.start_indent_if_broken(groups[group % groups.len()]);
                }
                Call::Indent(kind) => b.start_indent(*kind),
                Call::Fill => b.start_fill(),
                Call::Rows => groups.push(b.start_rows()),
                Call::Row(rows) => b.start_row(groups[rows % groups.len()]),
                Call::Hanging(from_line) => b.start_hanging(*from_line),
                Call::EndFirstLine => b.end_first_line(),
                Call::End if open == 0 => continue,
                Call::End => b.end(),
            }
            match call {
                Call::Group | Call::GroupWith(_) => {
                    open += 1;
                    for line in lines.drain(..) {
                        b.set_group(line, groups[groups.len() - 1]);
                    }
                }
                Call::Indent(_)
                | Call::IndentIfBroken(_)
                | Call::Fill
                | Call::Rows
                | Call::Row(_)
                | Call::Hanging(_) => {
                    open += 1;
                }
                Call::End => open -= 1,
                _ => {}
            }
        }
        match tokens.kind(token) {
            Some(SyntaxKind::Semi) if rewrites => {
                b.start_rewrite(RewriteKind::Semicolon, token..token + 1);
                b.end();
            }
            Some(SyntaxKind::LongLiteral) if rewrites => {
                b.start_rewrite(RewriteKind::LongSuffix, token..token + 1);
                b.made(made("1L"));
                b.end();
            }
            _ => b.token(token),
        }
    }
    for _ in 0..open {
        b.end();
    }
    print(&b.finish().unwrap(), tokens, options).unwrap()
}

#[test]
fn a_flat_group_before_a_deeper_line_leaves_no_line_empty() {
    let rule = |b: &mut Builder<'_>, t: &[u32]| {
        let group = b.start_group();
        b.token(t[0]);
        b.line();
        b.token(t[1]);
        b.end();
        b.start_indent(IndentKind::Continuation);
        b.hard_line();
        b.token(t[2]);
        b.empty_line_if_broken(group);
        b.token(t[3]);
        b.end();
    };
    let text = "aaaaaaaaaa bbbbbbbb\n    c\n    d\n";
    assert_eq!(printed(text, rule), text);
}

#[test]
fn a_changed_comment_and_an_escape_can_be_before_the_group_of_an_empty_line() {
    let changed = |b: &mut Builder<'_>, t: &[u32]| {
        b.token(t[0]);
        let before = b.empty_line_if_next_broken();
        b.start_rewrite(RewriteKind::LineCommentSpace, t[1]..t[1] + 1);
        b.made(made("// b"));
        b.end();
        b.hard_line();
        let group = b.start_group();
        b.set_group(before, group);
        b.token(t[2]);
        b.line();
        b.token(t[3]);
        b.end();
    };
    assert_eq!(
        printed("a\n//b\ncccccccccccc dddddddddd", changed),
        "a\n\n// b\ncccccccccccc\ndddddddddd\n"
    );
    let escaped = |b: &mut Builder<'_>, t: &[u32]| {
        b.token(t[0]);
        let before = b.empty_line_if_next_broken();
        b.token(t[1]);
        let group = b.start_group();
        b.set_group(before, group);
        b.token(t[2]);
        b.line();
        b.token(t[3]);
        b.end();
    };
    assert_eq!(
        printed("a\n\\u0020cccccccccccc dddddddddd", escaped),
        // An escape is written right after the text before it.
        "a§0020\n\ncccccccccccc\ndddddddddd\n"
    );
}

/// The random layouts below found these. An indent and code are between the empty line and its group, so
/// the comment starts at another column than the empty line's.
#[test]
fn an_empty_line_goes_with_no_group_that_code_is_before() {
    let cases = [
        (
            "a.1.+a§0020a§0020/**k\r  l*/1int",
            8,
            vec![
                vec![Call::Fill],
                vec![],
                vec![Call::Group],
                vec![],
                vec![Call::EmptyLineIfNextBroken],
                vec![],
                vec![],
                vec![Call::IndentIfBroken(0), Call::Line],
            ],
        ),
        (
            "a1. 1a§0020/**k\r  l*/§0020..",
            6,
            vec![
                vec![Call::Group],
                vec![Call::Space, Call::End],
                vec![Call::EmptyLineIfNextBroken, Call::Indent(IndentKind::Block)],
                vec![],
                vec![Call::Line],
                vec![],
            ],
        ),
    ];
    for (text, line_width, calls) in cases {
        let options = PrintOptions {
            line_width,
            line_ending: "\n",
            ..OPTIONS
        };
        let run = |text: &str| {
            run(&Lexed::new(text), &calls, options, false)
                .text()
                .to_owned()
        };
        let first = run(&text.replace('§', "\\u"));
        assert!(!first.contains("\n\n"), "{first}");
        assert_eq!(run(&first), first);
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 1024,
        max_global_rejects: 1 << 16,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// Whatever a rule asks for, the result has the tokens of the file, and the same rule leaves
    /// the result as it is.
    #[test]
    fn any_layout_keeps_the_tokens_and_is_stable(
        text in any_text(),
        calls in prop::collection::vec(prop::collection::vec(any_call(), 0..4), 1..12),
        line_ending in prop::sample::select(vec!["\n", "\r", "\r\n"]),
        line_width in prop_oneof![1_u16..12, 1_u16..40],
    ) {
        let options = PrintOptions { line_width, line_ending, ..OPTIONS };
        let run = |tokens: &Lexed| run(tokens, &calls, options, false).text().to_owned();
        let tokens = Lexed::new(&text);
        prop_assume!(tokens.is_right);
        let first = run(&tokens);
        let again = Lexed::new(&first);
        prop_assert_eq!(contents(&tokens), contents(&again), "{:?}", first);
        prop_assert_eq!(run(&again), first);
    }
}

#[test]
fn the_options_are_those_of_the_settings() {
    let settings = FormatterSettings {
        indent_width: 3,
        line_width: 70,
        line_ending: ferrocup_config::LineEnding::Cr,
        ..FormatterSettings::default()
    };
    let options = PrintOptions::from(&settings);
    assert_eq!((options.indent_width, options.line_width), (3, 70));
    assert_eq!(options.line_ending, "\r");
}

/// A comment that is refused is not written first: at a column far in, its lines can take more room
/// than the whole file may have.
#[test]
fn a_refused_comment_takes_no_room_at_its_column() {
    let words = "a ".repeat(2000);
    let (open, close) = ("{".repeat(10), "}".repeat(10));
    let text = format!("class A {{\n{open}/// {words}\\\n/// \nclass B {{}}{close}}}\n");
    let source = Arc::new(SourceText::from_string(text).unwrap());
    let tree = parse(&source, JavaVersion::NEWEST).unwrap().tree;
    let settings = FormatterSettings {
        indent_width: 16,
        ..FormatterSettings::default()
    };
    let mut formatter = Formatter::new(&tree, &settings);
    formatter.node(tree.root());
    let document = formatter.finish().unwrap();
    let options = PrintOptions::from(&settings);
    let printed = print_up_to(&document, &tree, options, 64 << 10).unwrap();
    assert_eq!(printed.refused.len(), 1);
}
