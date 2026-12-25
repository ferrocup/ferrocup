//! Blocks and statements (JLS 14).

use ferrocup_java_syntax::{SyntaxKind, TokenSet, token_sets};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::TextRange;

use super::annotations::at_annotation;
use super::declarations::{
    MODIFIERS, Modifiers, Place, at_local_declaration, at_type_declaration, modifiers,
    modifiers_end, modifiers_node, type_declaration,
};
use super::expressions::{at_expression, expression};
use super::members::{
    Names, at_receiver, declarators, receiver, unnamed_brackets, unnamed_variable,
};
use super::patterns::{at_pattern, ends_pattern, switch_pattern};
use super::types::{
    at_type, dimensions, named_type, restricted_before_annotated_bracket, restricted_type_name,
    scan_type, type_,
};
use super::{MEMBER_ONLY, name_part};
use crate::Construct;
use crate::errors::{Expected, Rule};
use crate::parser::{Braces, Label, Marker, ModifierRun, Parser};
use crate::tokens::Commas;

/// The modifiers that a declaration in a block may start with. Those of a member are none, though
/// javac's parser takes them after one of these.
const LOCAL_START: TokenSet = TokenSet::new(&[
    SyntaxKind::FinalKw,
    SyntaxKind::AbstractKw,
    SyntaxKind::StrictfpKw,
    SyntaxKind::At,
    SyntaxKind::ClassKw,
    SyntaxKind::InterfaceKw,
    SyntaxKind::EnumKw,
]);

/// The tokens that start a statement, wherever they stand, or are one.
const STATEMENT_START: TokenSet = LOCAL_START
    .with(SyntaxKind::LBrace)
    .with(SyntaxKind::Semi)
    .with(SyntaxKind::IfKw)
    .with(SyntaxKind::AssertKw)
    .with(SyntaxKind::SwitchKw)
    .with(SyntaxKind::WhileKw)
    .with(SyntaxKind::DoKw)
    .with(SyntaxKind::ForKw)
    .with(SyntaxKind::BreakKw)
    .with(SyntaxKind::ContinueKw)
    .with(SyntaxKind::ReturnKw)
    .with(SyntaxKind::ThrowKw)
    .with(SyntaxKind::SynchronizedKw)
    .with(SyntaxKind::TryKw);

/// What a label of a `switch` starts with.
const LABEL: TokenSet = TokenSet::new(&[SyntaxKind::CaseKw, SyntaxKind::DefaultKw]);

/// `{ a; }` (JLS 14.2). A `{` is next.
pub(crate) fn block(parser: &mut Parser) {
    let node = parser.start();
    parser.in_braces(Braces::Block, |parser| {
        parser.bump_any();
        statements(parser, List::Block);
    });
    parser.expect(SyntaxKind::RBrace);
    node.finish(parser, SyntaxKind::Block);
}

/// The block of a constructor (JLS 8.8.7). A `{` is next.
pub(crate) fn constructor_body(parser: &mut Parser) {
    let node = parser.start();
    parser.in_braces(Braces::Block, |parser| {
        parser.bump_any();
        statements(parser, List::Constructor);
    });
    parser.expect(SyntaxKind::RBrace);
    node.finish(parser, SyntaxKind::Block);
}

/// Which statements a list is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum List {
    Block,
    /// Those of a constructor, where the call of another one was the first up to Java 24.
    Constructor,
    /// Those after a label of a `switch`.
    Switch,
}

/// A block, or the error that there is none.
fn need_block(parser: &mut Parser) {
    if parser.at(SyntaxKind::LBrace) {
        block(parser);
    } else {
        parser.missing(Expected::Token(SyntaxKind::LBrace));
    }
}

/// Statements up to a `}`, or in a `switch` up to its next label, as children of the node that is
/// open.
fn statements(parser: &mut Parser, list: List) {
    let mut count = 0;
    // Whether the call of a constructor was seen.
    let mut is_called = false;
    let mut progress = Parser::progress();
    while !parser.at(SyntaxKind::RBrace) && progress.goes_on(parser) {
        if (parser.has_labels() && parser.at_set(LABEL)) || at_member_after_lost_brace(parser) {
            break;
        }
        if at_statement(parser) {
            let call = statement(parser, false);
            if let Some(call) = call.filter(|_| list == List::Constructor && !is_called) {
                is_called = true;
                if count > 0 {
                    parser.needs_version_at(call, Construct::StatementBeforeConstructorCall);
                }
            }
            count += 1;
        } else {
            let mut end = STATEMENT_START.with(SyntaxKind::RBrace);
            if parser.has_labels() {
                end = end.union(LABEL);
            }
            if parser.is_left_open() {
                end = end.union(MEMBER_ONLY);
            }
            parser.skip_item(end, Expected::Statement);
        }
    }
}

/// Whether a member is next in a block that a lost `}` left open, so that the block ends there: something
/// with a modifier that nothing in a block has, or a method with a body.
fn at_member_after_lost_brace(parser: &mut Parser) -> bool {
    if !parser.is_left_open() {
        return false;
    }
    let run = parser.modifier_run(modifier_run);
    let has_member_only = run
        .member_only
        .is_some_and(|place| place >= parser.position());
    has_member_only || run.has_method
}

fn modifier_run(parser: &Parser) -> ModifierRun {
    let first = parser.position();
    let end = modifiers_end(parser, 0);
    let mut member_only = None;
    let mut ahead = 0;
    while ahead < end {
        if parser.nth_at_set(ahead, MEMBER_ONLY) {
            member_only = Some(first + ahead);
        }
        // Arguments of an annotation may hold a class with modifiers.
        ahead = parser.closer(ahead).unwrap_or(ahead) + 1;
    }
    ModifierRun {
        first,
        end: first + end,
        member_only,
        has_method: at_method(parser, end),
    }
}

/// Whether a method starts at a token, which has a body or a `throws`. A record in a block looks like one.
fn at_method(parser: &Parser, first: usize) -> bool {
    let type_ = if parser.nth_at(first, SyntaxKind::Lt) {
        parser.closer(first).map_or(first, |closer| closer + 1)
    } else {
        first
    };
    if parser.nth_at(type_, SyntaxKind::RecordKw) {
        return false;
    }
    let name = if parser.nth_at(type_, SyntaxKind::VoidKw) {
        Some(type_ + 1)
    } else {
        scan_type(parser, type_)
    };
    name.filter(|&name| parser.nth_at(name, SyntaxKind::Identifier))
        .filter(|&name| parser.nth_at(name + 1, SyntaxKind::LParen))
        .and_then(|name| parser.closer(name + 1))
        .is_some_and(|closer| {
            parser.nth_at(closer + 1, SyntaxKind::LBrace)
                || parser.nth_at(closer + 1, SyntaxKind::ThrowsKw)
        })
}

fn at_statement(parser: &Parser) -> bool {
    parser.at_set(STATEMENT_START) || at_expression(parser) || at_variable(parser)
}

/// The statement inside another, such as after an `else`. A declaration cannot be one (JLS 14.5).
fn body(parser: &mut Parser) {
    if at_statement(parser) {
        statement(parser, true);
    } else {
        parser.missing(Expected::Statement);
    }
}

/// A statement, or a declaration in a block (JLS 14.2 and 14.5). [`at_statement`] says yes. Gives where
/// a constructor is called, if that is what it does.
fn statement(parser: &mut Parser, is_body: bool) -> Option<TextRange> {
    match parser.kind() {
        SyntaxKind::LBrace => block(parser),
        SyntaxKind::Semi => {
            let node = parser.start();
            parser.bump(SyntaxKind::Semi);
            node.finish(parser, SyntaxKind::EmptyStmt);
        }
        SyntaxKind::IfKw => if_statement(parser),
        SyntaxKind::AssertKw => assert_statement(parser),
        SyntaxKind::SwitchKw => switch_statement(parser),
        SyntaxKind::WhileKw => while_statement(parser),
        SyntaxKind::DoKw => do_statement(parser),
        SyntaxKind::ForKw => for_statement(parser),
        SyntaxKind::BreakKw => jump(parser, SyntaxKind::BreakStmt),
        SyntaxKind::ContinueKw => jump(parser, SyntaxKind::ContinueStmt),
        SyntaxKind::ReturnKw => return_statement(parser),
        SyntaxKind::ThrowKw => throw_statement(parser),
        SyntaxKind::SynchronizedKw => synchronized_statement(parser),
        SyntaxKind::TryKw => try_statement(parser),
        _ if at_yield(parser) => yield_statement(parser),
        _ if parser.at(SyntaxKind::Identifier) && parser.nth_at(1, SyntaxKind::Colon) => {
            labeled_statement(parser);
        }
        _ if parser.at_set(LOCAL_START) || at_local_declaration(parser) => {
            local_declaration(parser, is_body);
        }
        _ if at_variable(parser) => {
            if is_body {
                parser.invalid(parser.range(), Rule::DeclarationAsBody);
            }
            let node = parser.start();
            let declaration = parser.start();
            variables(parser, declaration, Modifiers::default(), Header::None);
            parser.expect(SyntaxKind::Semi);
            node.finish(parser, SyntaxKind::LocalVariableStmt);
        }
        _ => return expression_statement(parser),
    }
    None
}

// Declarations.

/// Whether a declaration of a variable without modifiers starts at the next token (JLS 14.4): a type,
/// and then a name. javac's parser takes no `void` here.
fn at_variable(parser: &Parser) -> bool {
    !parser.at(SyntaxKind::VoidKw)
        && scan_type(parser, 0).is_some_and(|end| parser.nth_at(end, SyntaxKind::Identifier))
}

/// A declaration that starts with a modifier, or of a class or an interface (JLS 14.3 and 14.4).
fn local_declaration(parser: &mut Parser, is_body: bool) {
    const OF_CLASS: TokenSet = TokenSet::new(&[SyntaxKind::AbstractKw, SyntaxKind::StrictfpKw]);
    let is_of_class = parser.at_set(OF_CLASS);
    if is_body {
        parser.invalid(parser.range(), Rule::DeclarationAsBody);
    }
    // javac's parser finds it only where it comes first. An older version has no sealed class at all.
    let is_sealed = parser.at(SyntaxKind::SealedKw) || parser.at(SyntaxKind::NonSealedKw);
    if is_sealed && parser.version() >= Construct::SealedClass.first_version() {
        parser.invalid(parser.range(), Rule::SealedLocalClass);
    }
    let node = parser.start();
    let (modifiers, written) = modifiers_node(parser);
    if at_type_declaration(parser, Place::Local) {
        type_declaration(parser, node, modifiers, Place::Local);
        return;
    }
    if is_of_class {
        parser.missing(Expected::Declaration);
    }
    let declaration = match written {
        Some(written) => parser.wrap(written),
        None => parser.start(),
    };
    // Where the code is nested too deeply, the modifiers are alone in the statement.
    let kind = if declaration.is_refused() {
        SyntaxKind::Error
    } else {
        SyntaxKind::LocalVariableStmt
    };
    variables(parser, declaration, modifiers, Header::None);
    parser.expect(SyntaxKind::Semi);
    node.finish(parser, kind);
}

/// Where a variable is declared.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Header {
    /// In a statement of its own.
    None,
    For,
    /// It is a resource, which needs a value.
    Try,
}

/// `int a, b = 1` after its modifiers, and without a `;` (JLS 14.4).
fn variables(parser: &mut Parser, node: Marker, modifiers: Modifiers, header: Header) -> Variables {
    let word = local_type(parser, modifiers.count == 0 && modifiers.annotations == 0);
    let names = if header == Header::Try {
        Names::Resource
    } else {
        Names::Local
    };
    let found = declarators(parser, names);
    // Such a declaration has one name, and no brackets (JLS 14.4).
    if let Some((range, word)) = word
        && let Some(second) = found.brackets.or(found.others)
    {
        let (range, rule) = match word {
            SyntaxKind::VarKw if found.brackets.is_some() => (second, Rule::InferredWithBrackets),
            SyntaxKind::VarKw => (second, Rule::InferredWithOthers),
            _ => (range, Rule::RestrictedTypeName(word)),
        };
        parser.invalid(range, rule);
    }
    node.finish(parser, SyntaxKind::LocalVariableDecl);
    Variables {
        is_one: found.others.is_none(),
        has_value: found.has_value,
    }
}

/// The type of a local variable, or `var` (JLS 14.4). Gives a word that javac's parser takes for a
/// type which is inferred. That is `var`, and in Java 14 to 16 also `yield` and `record`, where no
/// modifier comes first and also before brackets with an annotation.
fn local_type(parser: &mut Parser, is_first: bool) -> Option<(TextRange, SyntaxKind)> {
    let range = parser.range();
    let word = restricted_type_name(parser);
    let is_alone = parser.nth_at(1, SyntaxKind::Identifier);
    match word {
        Some(SyntaxKind::VarKw) if is_alone => {
            let node = parser.start();
            parser.bump(SyntaxKind::VarKw);
            node.finish(parser, SyntaxKind::VarType);
            return Some((range, SyntaxKind::VarKw));
        }
        Some(SyntaxKind::VarKw) if parser.nth_at(1, SyntaxKind::LBracket) => {
            parser.invalid(range, Rule::InferredWithBrackets);
        }
        Some(word) if is_alone && is_first && parser.version() < JavaVersion::JAVA_17 => {
            named_type(parser);
            return Some((range, word));
        }
        _ => {}
    }
    let restricted = restricted_before_annotated_bracket(parser);
    if type_(parser).is_none() {
        parser.missing(Expected::Type);
    }
    let (range, rule, is_refused) = restricted?;
    if is_refused {
        parser.invalid(range, rule);
        return None;
    }
    word.map(|word| (range, word))
}

struct Variables {
    is_one: bool,
    has_value: bool,
}

/// Whether a variable is declared at the next token, in the parentheses of a `for` or a `try`.
fn at_header_variable(parser: &Parser) -> bool {
    parser.at(SyntaxKind::FinalKw) || at_annotation(parser, 0) || at_variable(parser)
}

/// A variable in the parentheses of a `for` or a `try` (JLS 14.14 and 14.20.3).
fn header_variables(parser: &mut Parser, header: Header) -> Variables {
    let node = parser.start();
    let start = parser.range();
    let modifiers = if parser.at(SyntaxKind::FinalKw) || at_annotation(parser, 0) {
        modifiers(parser)
    } else {
        Modifiers::default()
    };
    if modifiers.count > usize::from(modifiers.is_final) {
        parser.invalid(start, Rule::ModifierOfVariable);
    }
    variables(parser, node, modifiers, header)
}

// Statements.

/// `a: b;` (JLS 14.7).
fn labeled_statement(parser: &mut Parser) {
    let node = parser.start();
    name_part(parser);
    parser.bump(SyntaxKind::Colon);
    body(parser);
    node.finish(parser, SyntaxKind::LabeledStmt);
}

/// `a();` (JLS 14.8). Only some expressions are statements. Gives where a constructor is called, if that
/// is what it does.
fn expression_statement(parser: &mut Parser) -> Option<TextRange> {
    let node = parser.start();
    let call = statement_expression(parser, true);
    parser.expect(SyntaxKind::Semi);
    node.finish(parser, SyntaxKind::ExprStmt);
    call
}

/// An expression that is a statement, or stands for one in a `for` (JLS 14.8 and 14.14.1).
///
/// Where a declaration may stand too, javac's parser reads type arguments after a name and a `<`. So
/// `a < b = c` is no statement there, and it is none by JLS 15.26 either, as no variable is before the `=`.
fn statement_expression(parser: &mut Parser, may_declare: bool) -> Option<TextRange> {
    let start = parser.range();
    let is_comparison = may_declare && at_comparison(parser);
    match expression(parser) {
        Some(expression) if expression.is_statement && !is_comparison => {
            return expression.constructor_call;
        }
        Some(_) => parser.invalid(start, Rule::NotAStatement),
        None => parser.missing(Expected::Expression),
    }
    None
}

/// Whether a name and a `<` are next.
fn at_comparison(parser: &Parser) -> bool {
    let mut ahead = 0;
    while parser.nth_at(ahead, SyntaxKind::Identifier) && parser.nth_at(ahead + 1, SyntaxKind::Dot)
    {
        ahead += 2;
    }
    parser.nth_at(ahead, SyntaxKind::Identifier) && parser.nth_at(ahead + 1, SyntaxKind::Lt)
}

/// What a function reads, in parentheses. They may be missing.
fn in_parentheses(parser: &mut Parser, read: impl FnOnce(&mut Parser)) {
    if !parser.at(SyntaxKind::LParen) {
        parser.missing(Expected::Token(SyntaxKind::LParen));
        read(parser);
        // One that closes brackets around this is not its own.
        if !parser.at_end_around() {
            parser.expect(SyntaxKind::RParen);
        }
        return;
    }
    parser.in_brackets(|parser, end| {
        parser.bump(SyntaxKind::LParen);
        read(parser);
        if let Some(end) = end {
            parser.skip_to(end, Expected::Token(SyntaxKind::RParen));
        }
        parser.expect(SyntaxKind::RParen);
    });
}

/// `(a)` after a keyword, as children of the node that is open.
fn condition(parser: &mut Parser) {
    in_parentheses(parser, need_expression);
}

fn need_expression(parser: &mut Parser) {
    if expression(parser).is_none() {
        parser.missing(Expected::Expression);
    }
}

/// `if (a) b; else if (c) d; else e;` (JLS 14.9), however long it is.
fn if_statement(parser: &mut Parser) {
    let node = parser.start();
    loop {
        let clause = parser.start();
        parser.bump(SyntaxKind::IfKw);
        condition(parser);
        body(parser);
        clause.finish(parser, SyntaxKind::IfClause);
        if !parser.eat(SyntaxKind::ElseKw) {
            break;
        }
        if !parser.at(SyntaxKind::IfKw) {
            body(parser);
            break;
        }
    }
    node.finish(parser, SyntaxKind::IfStmt);
}

/// `assert a : b;` (JLS 14.10).
fn assert_statement(parser: &mut Parser) {
    let node = parser.start();
    parser.bump(SyntaxKind::AssertKw);
    need_expression(parser);
    if parser.eat(SyntaxKind::Colon) {
        need_expression(parser);
    }
    parser.expect(SyntaxKind::Semi);
    node.finish(parser, SyntaxKind::AssertStmt);
}

/// `switch (a) { case b: c; }` (JLS 14.11).
fn switch_statement(parser: &mut Parser) {
    let node = parser.start();
    parser.bump(SyntaxKind::SwitchKw);
    switch_parts(parser, false);
    node.finish(parser, SyntaxKind::SwitchStmt);
}

/// What comes after the `switch` in a statement, or in an expression, which has a value (JLS 14.11 and
/// 15.28), as children of the node that is open.
pub(crate) fn switch_parts(parser: &mut Parser, has_value: bool) {
    condition(parser);
    if parser.at(SyntaxKind::LBrace) {
        switch_block(parser, has_value);
    } else {
        parser.missing(Expected::Token(SyntaxKind::LBrace));
    }
}

/// The labels of a `switch` and what each leads to (JLS 14.11.1). A `{` is next.
fn switch_block(parser: &mut Parser, has_value: bool) {
    let node = parser.start();
    parser.in_braces(Braces::Switch, |parser| {
        parser.bump(SyntaxKind::LBrace);
        let mut progress = Parser::progress();
        while !parser.at(SyntaxKind::RBrace) && progress.goes_on(parser) {
            if parser.at_set(LABEL) {
                switch_case(parser, has_value);
            } else if at_member_after_lost_brace(parser) {
                break;
            } else {
                let mut end = LABEL.with(SyntaxKind::RBrace);
                if parser.is_left_open() {
                    end = end.union(MEMBER_ONLY);
                }
                parser.skip_item(end, Expected::SwitchLabel);
            }
        }
    });
    parser.expect(SyntaxKind::RBrace);
    node.finish(parser, SyntaxKind::SwitchBlock);
}

/// `case a: b;` or `case a -> b;` (JLS 14.11.1). In a `switch` that has a value, any expression may come
/// after the `->`.
fn switch_case(parser: &mut Parser, has_value: bool) {
    let node = parser.start();
    switch_label(parser);
    if !parser.at(SyntaxKind::Arrow) {
        if parser.expect(SyntaxKind::Colon) {
            statements(parser, List::Switch);
        }
        node.finish(parser, SyntaxKind::SwitchGroup);
        return;
    }
    parser.needs_version(Construct::SwitchRule);
    parser.bump(SyntaxKind::Arrow);
    if parser.at(SyntaxKind::LBrace) {
        block(parser);
    } else if parser.at(SyntaxKind::ThrowKw) {
        throw_statement(parser);
    } else if has_value && at_expression(parser) {
        let node = parser.start();
        need_expression(parser);
        parser.expect(SyntaxKind::Semi);
        node.finish(parser, SyntaxKind::ExprStmt);
    } else if at_expression(parser) {
        expression_statement(parser);
    } else {
        parser.missing(Expected::RuleBody);
        parser.skip_until(LABEL.with(SyntaxKind::RBrace), Expected::RuleBody);
    }
    node.finish(parser, SyntaxKind::SwitchRule);
}

/// `case a, b` or `default` (JLS 14.11.1).
fn switch_label(parser: &mut Parser) {
    let node = parser.start();
    if !parser.eat(SyntaxKind::DefaultKw) {
        parser.bump(SyntaxKind::CaseKw);
        let mut last = CaseItem::Constant;
        loop {
            last = case_item(parser, last);
            if !parser.at(SyntaxKind::Comma) {
                break;
            }
            parser.needs_version(Construct::SeveralConstants);
            parser.bump(SyntaxKind::Comma);
        }
        if parser.keyword() == Some(SyntaxKind::WhenKw) {
            if last != CaseItem::Pattern {
                parser.invalid(parser.range(), Rule::GuardWithoutPattern);
            }
            let guard = parser.start();
            parser.bump(SyntaxKind::WhenKw);
            parser.with_label(Label::Outside, need_expression);
            guard.finish(parser, SyntaxKind::Guard);
        }
    }
    node.finish(parser, SyntaxKind::SwitchLabel);
}

/// What a part of a label of a `switch` is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CaseItem {
    Pattern,
    /// `null` alone, which a `default` may come after.
    Null,
    /// Any other constant, or a `default`.
    Constant,
}

/// `a`, `A a`, `null`, or the `default` right after a `null` (JLS 14.11.1).
fn case_item(parser: &mut Parser, before: CaseItem) -> CaseItem {
    if parser.at(SyntaxKind::DefaultKw) {
        if before != CaseItem::Null {
            parser.invalid(parser.range(), Rule::DefaultInCase);
        }
        let node = parser.start();
        parser.bump(SyntaxKind::DefaultKw);
        node.finish(parser, SyntaxKind::CaseDefault);
        return CaseItem::Constant;
    }
    if at_pattern(parser) {
        switch_pattern(parser);
        return CaseItem::Pattern;
    }
    let is_null = parser.at(SyntaxKind::Null) && ends_pattern(parser, 1);
    if is_null {
        parser.needs_version(Construct::CaseNull);
    }
    parser.with_label(Label::Outside, need_expression);
    if is_null {
        CaseItem::Null
    } else {
        CaseItem::Constant
    }
}

/// `while (a) b;` (JLS 14.12).
fn while_statement(parser: &mut Parser) {
    let node = parser.start();
    parser.bump(SyntaxKind::WhileKw);
    condition(parser);
    body(parser);
    node.finish(parser, SyntaxKind::WhileStmt);
}

/// `do a; while (b);` (JLS 14.13).
fn do_statement(parser: &mut Parser) {
    let node = parser.start();
    parser.bump(SyntaxKind::DoKw);
    body(parser);
    if parser.expect(SyntaxKind::WhileKw) {
        condition(parser);
        parser.expect(SyntaxKind::Semi);
    }
    node.finish(parser, SyntaxKind::DoStmt);
}

/// `for (int a = 0; b; c) d;` and `for (A b : c) d;` (JLS 14.14).
fn for_statement(parser: &mut Parser) {
    let node = parser.start();
    parser.bump(SyntaxKind::ForKw);
    let mut kind = SyntaxKind::ForStmt;
    in_parentheses(parser, |parser| kind = for_header(parser));
    body(parser);
    node.finish(parser, kind);
}

/// `int a = 0; b; c` or `A b : c`, as children of the node that is open. Gives which statement it is.
fn for_header(parser: &mut Parser) -> SyntaxKind {
    let mut kind = SyntaxKind::ForStmt;
    if at_header_variable(parser) {
        let variables = header_variables(parser, Header::For);
        if variables.is_one && !variables.has_value && parser.at(SyntaxKind::Colon) {
            kind = SyntaxKind::ForEachStmt;
        }
    } else if at_expression(parser) {
        expressions(parser);
    }
    if kind == SyntaxKind::ForEachStmt {
        parser.bump(SyntaxKind::Colon);
        need_expression(parser);
    } else {
        parser.expect(SyntaxKind::Semi);
        if at_expression(parser) {
            expression(parser);
        }
        parser.expect(SyntaxKind::Semi);
        if at_expression(parser) {
            expressions(parser);
        }
    }
    kind
}

/// `a(), b()` in a `for` (JLS 14.14.1).
fn expressions(parser: &mut Parser) {
    let node = parser.start();
    loop {
        // Only the first in a `for` may be a declaration to javac.
        let may_declare = parser.is_after(SyntaxKind::LParen);
        statement_expression(parser, may_declare);
        if !parser.eat(SyntaxKind::Comma) {
            break;
        }
    }
    node.finish(parser, SyntaxKind::ExprList);
}

/// `break a;` and `continue a;` (JLS 14.15 and 14.16).
fn jump(parser: &mut Parser, kind: SyntaxKind) {
    let node = parser.start();
    parser.bump_any();
    if parser.at(SyntaxKind::Identifier) {
        name_part(parser);
    }
    parser.expect(SyntaxKind::Semi);
    node.finish(parser, kind);
}

/// Whether `yield` starts a statement here, and is no name (JLS 14.21). The javac of each version from
/// 14 decides by the token after it, and takes more of them in later versions.
fn at_yield(parser: &Parser) -> bool {
    const VALUE: TokenSet = token_sets::LITERAL
        .with(SyntaxKind::Plus)
        .with(SyntaxKind::Minus)
        .with(SyntaxKind::NewKw)
        .with(SyntaxKind::SwitchKw)
        .with(SyntaxKind::ThisKw)
        .with(SyntaxKind::SuperKw);
    const FROM_JAVA_17: TokenSet = TokenSet::new(&[SyntaxKind::Bang, SyntaxKind::Tilde]);
    const FROM_JAVA_21: TokenSet = token_sets::PRIMITIVE_TYPE_KEYWORD.with(SyntaxKind::VoidKw);
    const STEP: TokenSet = TokenSet::new(&[SyntaxKind::PlusPlus, SyntaxKind::MinusMinus]);
    let version = parser.version();
    if !parser.at(SyntaxKind::YieldKw) || version < JavaVersion::JAVA_14 {
        return false;
    }
    if parser.nth_at(1, SyntaxKind::Underscore) {
        return version >= JavaVersion::JAVA_24;
    }
    if parser.nth_at(1, SyntaxKind::LParen) {
        // `yield (a);` is one, and `yield (a, b);` and `yield ();` could only call a method.
        let is_lambda = parser
            .closer(1)
            .is_some_and(|closer| parser.nth_at(closer + 1, SyntaxKind::Arrow));
        return match parser.commas(1) {
            _ if is_lambda => true,
            _ if parser.nth_at(2, SyntaxKind::RParen) => false,
            Commas::None => true,
            Commas::InTypeArguments => version >= JavaVersion::JAVA_23,
            Commas::Others => false,
        };
    }
    parser.nth_at(1, SyntaxKind::Identifier)
        || parser.nth_at_set(1, VALUE)
        || (version >= JavaVersion::JAVA_17 && parser.nth_at_set(1, FROM_JAVA_17))
        || (version >= JavaVersion::JAVA_21 && parser.nth_at_set(1, FROM_JAVA_21))
        // `yield++;` counts up a variable.
        || (parser.nth_at_set(1, STEP) && !parser.nth_at(2, SyntaxKind::Semi))
}

/// `yield a;` (JLS 14.21).
fn yield_statement(parser: &mut Parser) {
    let node = parser.start();
    parser.bump(SyntaxKind::YieldKw);
    need_expression(parser);
    parser.expect(SyntaxKind::Semi);
    node.finish(parser, SyntaxKind::YieldStmt);
}

/// `return a;` (JLS 14.17).
fn return_statement(parser: &mut Parser) {
    let node = parser.start();
    parser.bump(SyntaxKind::ReturnKw);
    expression(parser);
    parser.expect(SyntaxKind::Semi);
    node.finish(parser, SyntaxKind::ReturnStmt);
}

/// `throw a;` (JLS 14.18).
fn throw_statement(parser: &mut Parser) {
    let node = parser.start();
    parser.bump(SyntaxKind::ThrowKw);
    need_expression(parser);
    parser.expect(SyntaxKind::Semi);
    node.finish(parser, SyntaxKind::ThrowStmt);
}

/// `synchronized (a) {}` (JLS 14.19).
fn synchronized_statement(parser: &mut Parser) {
    let node = parser.start();
    parser.bump(SyntaxKind::SynchronizedKw);
    condition(parser);
    need_block(parser);
    node.finish(parser, SyntaxKind::SynchronizedStmt);
}

/// `try (a) {} catch (B c) {} finally {}` (JLS 14.20).
fn try_statement(parser: &mut Parser) {
    let node = parser.start();
    let keyword = parser.range();
    parser.bump(SyntaxKind::TryKw);
    let mut is_alone = true;
    if parser.at(SyntaxKind::LParen) {
        resources(parser);
        is_alone = false;
    }
    need_block(parser);
    while parser.at(SyntaxKind::CatchKw) {
        catch_clause(parser);
        is_alone = false;
    }
    if parser.at(SyntaxKind::FinallyKw) {
        let clause = parser.start();
        parser.bump(SyntaxKind::FinallyKw);
        need_block(parser);
        clause.finish(parser, SyntaxKind::FinallyClause);
        is_alone = false;
    }
    if is_alone {
        parser.invalid(keyword, Rule::TryAlone);
    }
    node.finish(parser, SyntaxKind::TryStmt);
}

/// `(A b = c; d)` after a `try` (JLS 14.20.3). A `(` is next.
fn resources(parser: &mut Parser) {
    let node = parser.start();
    in_parentheses(parser, |parser| {
        loop {
            // javac 8 takes `void` there, and later ones do not.
            let is_void = parser.version() == JavaVersion::JAVA_8 && parser.at(SyntaxKind::VoidKw);
            if is_void || at_header_variable(parser) {
                header_variables(parser, Header::Try);
            } else {
                resource_that_is_there(parser);
            }
            if !parser.eat(SyntaxKind::Semi) || parser.at(SyntaxKind::RParen) {
                break;
            }
        }
    });
    node.finish(parser, SyntaxKind::Resources);
}

/// A resource that names a variable or a field (JLS 14.20.3, JEP 213).
fn resource_that_is_there(parser: &mut Parser) {
    let start = parser.range();
    if at_expression(parser) {
        parser.needs_version(Construct::ResourceThatIsAVariable);
    }
    match expression(parser) {
        Some(expression) if expression.is_variable => {}
        Some(_) => parser.invalid(start, Rule::NotAResource),
        None => parser.missing(Expected::Resource),
    }
}

/// `catch (final A | B c) {}` (JLS 14.20).
fn catch_clause(parser: &mut Parser) {
    let node = parser.start();
    parser.bump(SyntaxKind::CatchKw);
    if parser.at(SyntaxKind::LParen) {
        in_parentheses(parser, |parser| {
            if at_type(parser) || parser.at_set(MODIFIERS) {
                catch_parameter(parser);
            } else {
                parser.missing(Expected::Type);
            }
        });
    } else {
        parser.missing(Expected::Token(SyntaxKind::LParen));
    }
    need_block(parser);
    node.finish(parser, SyntaxKind::CatchClause);
}

/// `final A | B c` (JLS 14.20). As in javac's parser, any type may stand here, and brackets after the
/// name.
fn catch_parameter(parser: &mut Parser) {
    let node = parser.start();
    let start = parser.range();
    let modifiers = modifiers(parser);
    if modifiers.count > usize::from(modifiers.is_final) {
        parser.invalid(start, Rule::ModifierOfParameter);
    }
    loop {
        if type_(parser).is_none() {
            parser.missing(Expected::Type);
        }
        if !parser.eat(SyntaxKind::Pipe) {
            break;
        }
    }
    if at_receiver(parser) {
        // It is none, and the error says so.
        receiver(parser, false, None);
    } else if parser.at(SyntaxKind::Underscore) {
        unnamed_variable(parser);
        unnamed_brackets(parser);
    } else if parser.at(SyntaxKind::Identifier) {
        name_part(parser);
    } else {
        parser.missing(Expected::Name);
    }
    dimensions(parser);
    node.finish(parser, SyntaxKind::CatchParameter);
}
