//! The layout rules, one for each kind of node.
//!
//! A rule is given a node and adds it to the layout: its tokens, its children and the whitespace
//! between them. It keeps no state.

mod annotations;
mod arrays;
mod calls;
mod control_flow;
mod declarations;
mod file;
mod imports;
mod lambdas;
mod lists;
mod literals;
mod members;
mod modules;
mod names;
mod operators;
mod patterns;
mod rows;
mod statements;
mod switch_and_try;
mod type_declarations;
mod types;
mod variables;

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};

pub(crate) use annotations::imported_of_type;

use crate::document::IndentKind;
use crate::formatter::Formatter;

type Rule = for<'f, 't> fn(&'f mut Formatter<'t>, SyntaxNode<'t>);

/// Adds a node to the layout, by the rule of its kind.
pub(crate) fn node<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    // Every kind of node has one. Without it, the tokens of the node are missing in the count.
    if let Some(rule) = rule(node.kind()) {
        rule(f, node);
    }
}

/// The rule of a kind of node, or `None` for the kind of a token.
#[expect(
    clippy::too_many_lines,
    reason = "one line for each kind of node, so that a kind is found by its name"
)]
const fn rule(kind: SyntaxKind) -> Option<Rule> {
    use SyntaxKind as Kind;
    let rule: Rule = match kind {
        Kind::CompilationUnit => file::compilation_unit,
        Kind::PackageDecl => file::package,
        Kind::ImportDecl => file::import,
        Kind::Name => file::name,
        Kind::ClassDecl
        | Kind::InterfaceDecl
        | Kind::EnumDecl
        | Kind::RecordDecl
        | Kind::AnnotationInterfaceDecl => type_declarations::type_declaration,
        Kind::ExtendsClause | Kind::ImplementsClause | Kind::PermitsClause => {
            type_declarations::clause
        }
        Kind::ClassBody => type_declarations::class_body,
        Kind::EnumBody => type_declarations::enum_body,
        Kind::EnumConstant => type_declarations::enum_constant,
        Kind::Modifiers => annotations::modifiers,
        Kind::Annotation => annotations::annotation,
        Kind::AnnotationArguments => annotations::arguments,
        Kind::ElementPair => annotations::pair,
        Kind::FieldDecl => members::field,
        Kind::VariableDeclarator => variables::declarator,
        Kind::MethodDecl | Kind::ConstructorDecl => members::method,
        Kind::CompactConstructorDecl | Kind::Initializer => members::spaced,
        Kind::Parameters | Kind::RecordHeader => members::parameter_list,
        Kind::Parameter | Kind::ReceiverParameter | Kind::RecordComponent => members::parameter,
        Kind::ThrowsClause => members::throws,
        Kind::DefaultValue => members::default_value,
        Kind::TypeParameters | Kind::TypeArguments => types::list,
        Kind::TypeParameter => types::parameter,
        Kind::TypeBound => types::bound,
        Kind::PrimitiveType
        | Kind::VoidType
        | Kind::VarType
        | Kind::ClassTypePart
        | Kind::Dimension
        | Kind::VariableArity => types::annotated,
        Kind::ClassType => types::class,
        Kind::ArrayType => types::array,
        Kind::Wildcard => types::wildcard,
        Kind::IntersectionType => types::intersection,
        Kind::Arguments => lists::call_arguments,
        Kind::ArrayInitializer | Kind::ElementArray => arrays::values,
        Kind::ArrayCreationExpr => arrays::creation,
        Kind::DimensionExpr => arrays::length,
        Kind::LambdaExpr => lambdas::lambda,
        Kind::LambdaParameters => lambdas::parameters,
        Kind::TypePattern | Kind::UnnamedPattern => patterns::typed,
        Kind::ComponentPatterns => lists::component_patterns,
        Kind::Block => statements::block,
        Kind::EmptyStmt | Kind::ExprStmt => statements::simple,
        Kind::LocalVariableStmt => statements::local_variables,
        Kind::LocalVariableDecl => control_flow::variables_in_header,
        Kind::IfStmt => control_flow::if_statement,
        Kind::IfClause | Kind::WhileStmt => control_flow::with_condition,
        Kind::DoStmt => control_flow::do_statement,
        Kind::ForStmt => control_flow::for_statement,
        Kind::ExprList => control_flow::expressions,
        Kind::ForEachStmt => control_flow::for_each,
        Kind::LabeledStmt => control_flow::labeled,
        Kind::BreakStmt | Kind::ContinueStmt => control_flow::jump_to_label,
        Kind::YieldStmt | Kind::ReturnStmt | Kind::ThrowStmt => control_flow::jump,
        Kind::AssertStmt => control_flow::assertion,
        Kind::SynchronizedStmt => control_flow::synchronized,
        Kind::SwitchStmt | Kind::SwitchExpr | Kind::CatchClause => switch_and_try::with_parentheses,
        Kind::SwitchBlock => switch_and_try::switch_block,
        Kind::SwitchGroup => switch_and_try::group,
        Kind::SwitchRule => switch_and_try::rule,
        Kind::SwitchLabel => switch_and_try::label,
        Kind::TryStmt | Kind::FinallyClause | Kind::Guard => switch_and_try::spaced,
        Kind::Resources => switch_and_try::resources,
        Kind::CatchParameter => switch_and_try::catch_parameter,
        Kind::BinaryExpr => operators::binary,
        Kind::ConditionalExpr => operators::conditional,
        Kind::InstanceofExpr => operators::instance_of,
        Kind::AssignExpr => operators::assignment,
        Kind::CastExpr => operators::cast,
        Kind::PrefixExpr => operators::prefix,
        Kind::ParenExpr => operators::parentheses,
        Kind::LiteralExpr => literals::literal,
        Kind::ClassLiteralExpr => calls::class_literal,
        Kind::NewExpr => calls::creation,
        Kind::ChainExpr => calls::chain,
        Kind::CallExpr
        | Kind::ConstructorCallExpr
        | Kind::NameExpr
        | Kind::ThisExpr
        | Kind::SuperExpr
        | Kind::FieldStep
        | Kind::CallStep
        | Kind::IndexStep
        | Kind::NewStep
        | Kind::ThisStep
        | Kind::SuperStep
        | Kind::ConstructorCallStep
        | Kind::MethodRefStep
        | Kind::PostfixStep
        | Kind::InferredParameter
        | Kind::RecordPattern
        | Kind::CaseDefault => calls::in_order,
        Kind::ModuleDecl => modules::module,
        Kind::ModuleBody => modules::body,
        Kind::RequiresDirective
        | Kind::ExportsDirective
        | Kind::OpensDirective
        | Kind::UsesDirective
        | Kind::ProvidesDirective => modules::directive,
        Kind::ToClause | Kind::WithClause => modules::clause,
        kind if is_copied(kind) => copied,
        _ => return None,
    };
    Some(rule)
}

/// Whether a kind of node is one that no layout is described for. It is copied, with all that is in it.
pub(crate) const fn is_copied(kind: SyntaxKind) -> bool {
    matches!(kind, SyntaxKind::Error)
}

// A kind of node that is added to the grammar does not compile until it has a rule.
const _: () = {
    let mut rest = SyntaxKind::ALL;
    while let [kind, after @ ..] = rest {
        // The kinds of node come last, and that of the root is the first of them.
        let is_node = *kind as u16 >= SyntaxKind::CompilationUnit as u16;
        assert!(
            rule(*kind).is_some() == is_node,
            "a kind of node has no rule"
        );
        rest = after;
    }
};

/// Adds a node as it stands in the file.
fn copied<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let (first, last) = (node.first_token().id(), node.last_token().id());
    f.copy(first.get()..last.get().saturating_add(1));
}

/// The children of a node: its nodes, and its tokens that the grammar reads.
fn children(node: SyntaxNode<'_>) -> impl Iterator<Item = SyntaxElement<'_>> {
    node.children_with_tokens()
        .filter(|child| child.token().is_none_or(|token| !token.is_skipped()))
}

/// Adds a child: a token, or a node by the rule of its kind.
fn add<'t>(f: &mut Formatter<'t>, child: SyntaxElement<'t>) {
    match child {
        SyntaxElement::Node(node) => f.node(node),
        SyntaxElement::Token(token) => f.token(token),
    }
}

/// Adds a child that goes on with a declaration, on a line of its own when a comment puts it there.
fn add_continued<'t>(f: &mut Formatter<'t>, child: SyntaxElement<'t>) {
    comments_continued(f, child);
    add(f, child);
}

/// Adds the comments before such a child.
fn comments_continued<'t>(f: &mut Formatter<'t>, child: SyntaxElement<'t>) {
    f.indent(IndentKind::Continuation, |f| {
        f.comments_before(first_token(child));
    });
}

/// Adds the items of a list and the commas between them, with a line element after each comma.
fn separated<'t>(f: &mut Formatter<'t>, items: impl Iterator<Item = SyntaxElement<'t>>) {
    let mut items = items.peekable();
    while let Some(item) = items.next() {
        add(f, item);
        if item.kind() == SyntaxKind::Comma && items.peek().is_some() {
            f.line();
        }
    }
}

/// The first token of a child.
fn first_token(child: SyntaxElement<'_>) -> SyntaxToken<'_> {
    match child {
        SyntaxElement::Node(node) => node.first_token(),
        SyntaxElement::Token(token) => token,
    }
}

/// The last token of a child.
fn last_token(child: SyntaxElement<'_>) -> SyntaxToken<'_> {
    match child {
        SyntaxElement::Node(node) => node.last_token(),
        SyntaxElement::Token(token) => token,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Arc;

    use ferrocup_config::FormatterSettings;
    use ferrocup_java_parser::parse;
    use ferrocup_java_version::JavaVersion;
    use ferrocup_text::SourceText;

    use super::*;
    use crate::printer::{PrintOptions, print};
    use crate::tokens::{Role, role};

    /// Something of each area of the language.
    const SOURCE: &str = r#"@A(b = {1}) package c.d;
import static e.F.*;
/** g */ public sealed class H<I extends J> extends K<? super L[]> implements M permits N {
  int o = 1, p[] = {2}; ; { }
  H() throws Q { this(1); }
  void r(H this, int... s) {
    t: for (int u = 0; u < v; u++) { break t; }
    for (var w : x) if (y) continue; else assert z : a;
    do b(); while (c); while (d) { return; }
    try (var e = f) { throw g; } catch (Q | R h) { } finally { }
    switch (i) { case 1: j(); default: }
    k = switch (l) { case M(int n, var _) when o -> 1; default -> { yield 2; } };
    p = q ? (R) s : t[1].u().new V(2) { } == w::x | (y) -> -z + "a" + b.class;
    synchronized (c) { class D { } } // e
  }
  enum F { G(1) { }, H; } record I(int j) { I { } } @interface K { int l() default 1; }
}
"#;

    /// Each kind of node adds its own tokens and nothing else, with the rest of the file copied around
    /// it.
    #[test]
    fn a_node_adds_its_own_tokens() {
        let text = Arc::new(SourceText::from_string(SOURCE.to_owned()).unwrap());
        let parsed = parse(&text, JavaVersion::NEWEST).unwrap();
        assert_eq!(parsed.errors, []);
        let settings = FormatterSettings {
            remove_redundant_semicolons: false,
            remove_lambda_parameter_parentheses: false,
            add_braces: false,
            ..FormatterSettings::default()
        };
        let options = PrintOptions::from(&settings);
        let is_text = |&token: &u32| role(&parsed.tree, token) == Role::Text;
        let end = parsed.tree.token_count();
        let mut kinds = BTreeSet::new();
        for node in parsed.tree.nodes().skip(1) {
            kinds.insert(format!("{:?}", node.kind()));
            // The rest of the file is copied around the node, so that the count comes out.
            let mut f = Formatter::new(&parsed.tree, &settings);
            let first = node.first_token().id().get();
            if let Some(before) = (0..first).rfind(is_text) {
                f.copy(0..before + 1);
                f.hard_line();
            }
            f.node(node);
            if let Some(after) = (f.next()..end).find(is_text) {
                f.hard_line();
                f.copy(after..(0..end).rfind(is_text).unwrap() + 1);
            }
            let document = f.finish().unwrap();
            let printed = print(&document, &parsed.tree, options).unwrap();
            let words = |text: &str| text.replace(char::is_whitespace, "");
            assert_eq!(words(printed.text()), words(SOURCE), "{:?}", node.kind());
        }
        assert!(kinds.len() > 90, "{}", kinds.len());
    }
}
