//! The layout rules, one for each kind of node.
//!
//! A rule is given a node and adds it to the document: its tokens, its children and the whitespace
//! between them. It keeps no state.

use std::ops::Range;

use ferrocup_java_syntax::{SyntaxKind, SyntaxNode, SyntaxTree};

use crate::document::DocumentBuilder;
use crate::tokens::{Role, role};

/// The builder of the document of a syntax tree.
pub(crate) type Builder<'t> = DocumentBuilder<'t, SyntaxTree>;

type Rule = for<'b, 't> fn(&'b mut Builder<'t>, SyntaxNode<'t>);

/// Adds a node to the document, by the rule of its kind.
pub(crate) fn node<'t>(builder: &mut Builder<'t>, node: SyntaxNode<'t>) {
    // Every kind of node has one. Without it, the tokens of the node are missing in the count.
    if let Some(rule) = rule(node.kind()) {
        rule(builder, node);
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
        Kind::CompilationUnit => file,
        // The kinds that no layout is described for.
        Kind::PackageDecl
        | Kind::ImportDecl
        | Kind::ModuleDecl
        | Kind::ModuleBody
        | Kind::RequiresDirective
        | Kind::ExportsDirective
        | Kind::OpensDirective
        | Kind::ToClause
        | Kind::UsesDirective
        | Kind::ProvidesDirective
        | Kind::WithClause
        | Kind::Name
        | Kind::Modifiers
        | Kind::ClassDecl
        | Kind::InterfaceDecl
        | Kind::EnumDecl
        | Kind::RecordDecl
        | Kind::AnnotationInterfaceDecl
        | Kind::TypeParameters
        | Kind::TypeParameter
        | Kind::TypeBound
        | Kind::ExtendsClause
        | Kind::ImplementsClause
        | Kind::PermitsClause
        | Kind::ClassBody
        | Kind::FieldDecl
        | Kind::VariableDeclarator
        | Kind::ArrayInitializer
        | Kind::MethodDecl
        | Kind::DefaultValue
        | Kind::ConstructorDecl
        | Kind::CompactConstructorDecl
        | Kind::Initializer
        | Kind::Parameters
        | Kind::Parameter
        | Kind::ReceiverParameter
        | Kind::ThrowsClause
        | Kind::EnumBody
        | Kind::EnumConstant
        | Kind::RecordHeader
        | Kind::RecordComponent
        | Kind::VariableArity
        | Kind::Block
        | Kind::LocalVariableDecl
        | Kind::LocalVariableStmt
        | Kind::EmptyStmt
        | Kind::LabeledStmt
        | Kind::ExprStmt
        | Kind::IfStmt
        | Kind::IfClause
        | Kind::AssertStmt
        | Kind::SwitchStmt
        | Kind::SwitchBlock
        | Kind::SwitchGroup
        | Kind::SwitchRule
        | Kind::SwitchLabel
        | Kind::CaseDefault
        | Kind::Guard
        | Kind::TypePattern
        | Kind::RecordPattern
        | Kind::ComponentPatterns
        | Kind::UnnamedPattern
        | Kind::WhileStmt
        | Kind::DoStmt
        | Kind::ForStmt
        | Kind::ExprList
        | Kind::ForEachStmt
        | Kind::BreakStmt
        | Kind::ContinueStmt
        | Kind::YieldStmt
        | Kind::ReturnStmt
        | Kind::ThrowStmt
        | Kind::SynchronizedStmt
        | Kind::TryStmt
        | Kind::Resources
        | Kind::CatchClause
        | Kind::CatchParameter
        | Kind::FinallyClause
        | Kind::PrimitiveType
        | Kind::VoidType
        | Kind::VarType
        | Kind::ClassType
        | Kind::ClassTypePart
        | Kind::ArrayType
        | Kind::Dimension
        | Kind::TypeArguments
        | Kind::Wildcard
        | Kind::Annotation
        | Kind::AnnotationArguments
        | Kind::ElementPair
        | Kind::ElementArray
        | Kind::Arguments
        | Kind::NameExpr
        | Kind::LiteralExpr
        | Kind::ThisExpr
        | Kind::SuperExpr
        | Kind::ParenExpr
        | Kind::ClassLiteralExpr
        | Kind::CallExpr
        | Kind::ConstructorCallExpr
        | Kind::NewExpr
        | Kind::ArrayCreationExpr
        | Kind::DimensionExpr
        | Kind::ChainExpr
        | Kind::FieldStep
        | Kind::CallStep
        | Kind::IndexStep
        | Kind::NewStep
        | Kind::ThisStep
        | Kind::SuperStep
        | Kind::ConstructorCallStep
        | Kind::MethodRefStep
        | Kind::PostfixStep
        | Kind::LambdaExpr
        | Kind::LambdaParameters
        | Kind::InferredParameter
        | Kind::SwitchExpr
        | Kind::PrefixExpr
        | Kind::CastExpr
        | Kind::IntersectionType
        | Kind::BinaryExpr
        | Kind::InstanceofExpr
        | Kind::ConditionalExpr
        | Kind::AssignExpr
        | Kind::Error => copied,
        _ => return None,
    };
    Some(rule)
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
fn copied<'t>(builder: &mut Builder<'t>, node: SyntaxNode<'t>) {
    let (first, last) = (node.first_token().id(), node.last_token().id());
    builder.copy(first.get()..last.get().saturating_add(1));
}

/// Adds the whole file as it stands, from its first text to its last.
///
/// The root is the one node that can start or end in whitespace. What of it is an escape is written
/// before and after the text.
fn file<'t>(builder: &mut Builder<'t>, node: SyntaxNode<'t>) {
    let tree = node.tree();
    let is_text = |&token: &u32| role(tree, token) == Role::Text;
    let tokens = 0..tree.token_count();
    let first = tokens.clone().find(is_text);
    let last = tokens.clone().rev().find(is_text);
    // Without a text, all of it is after the text.
    let text = match first.zip(last) {
        Some((first, last)) => first..last.saturating_add(1),
        None => 0..0,
    };
    let escapes = |tokens: Range<u32>, builder: &mut Builder<'t>| {
        for token in tokens.filter(|&token| role(tree, token) == Role::Escaped) {
            builder.token(token);
        }
    };
    escapes(0..text.start, builder);
    if !text.is_empty() {
        builder.copy(text.clone());
    }
    escapes(text.end..tokens.end, builder);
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

    /// Each kind of node is copied from inside its file as well as a whole file is.
    #[test]
    fn a_node_that_is_copied_is_its_own_text() {
        let text = Arc::new(SourceText::from_string(SOURCE.to_owned()).unwrap());
        let parsed = parse(&text, JavaVersion::NEWEST).unwrap();
        assert_eq!(parsed.errors, []);
        let settings = FormatterSettings::default();
        let options = PrintOptions::from(&settings);
        let mut kinds = BTreeSet::new();
        for node in parsed.tree.nodes().skip(1) {
            kinds.insert(format!("{:?}", node.kind()));
            // The rest of the file is copied around the node, so that the count comes out.
            let mut builder = Builder::new(&parsed.tree);
            let (first, last) = (node.first_token().id().get(), node.last_token().id().get());
            let is_text = |&token: &u32| role(&parsed.tree, token) == Role::Text;
            let before = (0..first).rfind(is_text);
            let after = (last + 1..parsed.tree.token_count()).find(is_text);
            if let Some(before) = before {
                builder.copy(0..before + 1);
                builder.hard_line();
            }
            super::node(&mut builder, node);
            if let Some(after) = after {
                builder.hard_line();
                let end = (0..parsed.tree.token_count()).rfind(is_text).unwrap();
                builder.copy(after..end + 1);
            }
            let printed = print(&builder.finish().unwrap(), &parsed.tree, options).unwrap();
            let own = node.text();
            assert!(printed.text().contains(own), "{:?}: {own}", node.kind());
        }
        assert!(kinds.len() > 90, "{}", kinds.len());
    }
}
