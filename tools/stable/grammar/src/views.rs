//! Writes the typed views as Rust: a struct for each kind of node, with an accessor for each role, and
//! an enum for each choice.
//!
//! The text is not laid out here. rustfmt does that afterwards.

use std::fmt::Write as _;

use crate::description::{Choice, Description, Error, Node, Sort};
use crate::kinds::{HEADER, constant_name};
use crate::roles::{Anchor, Role, roles};

/// Why the views could not be written.
#[derive(Debug)]
pub(crate) enum ViewError {
    /// The description is wrong.
    Description(Error),
    /// The text could not be written.
    Format(std::fmt::Error),
}

impl std::fmt::Display for ViewError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Description(error) => error.fmt(f),
            Self::Format(error) => error.fmt(f),
        }
    }
}

impl From<std::fmt::Error> for ViewError {
    fn from(error: std::fmt::Error) -> Self {
        Self::Format(error)
    }
}

impl From<Error> for ViewError {
    fn from(error: Error) -> Self {
        Self::Description(error)
    }
}

/// The syntax tree's file of typed views.
pub(crate) fn views(description: &Description) -> Result<String, ViewError> {
    let mut body = String::new();
    for node in &description.nodes {
        node_view(&mut body, description, node)?;
    }
    for choice in &description.choices {
        choice_view(&mut body, description, choice)?;
    }

    let mut out = String::from(HEADER);
    let support: Vec<_> = ["Anchor", "TypedNode", "TypedNodes", "TypedTokens"]
        .into_iter()
        .filter(|name| body.contains(name))
        .collect();
    writeln!(
        out,
        "use crate::ast::{{self, {}}};\nuse crate::{{SyntaxKind, SyntaxNode}};",
        support.join(", ")
    )?;
    if body.contains("SyntaxToken") {
        out.push_str("use crate::SyntaxToken;\n");
    }
    if body.contains(" TokenSet::") {
        out.push_str("use crate::TokenSet;\n");
    }
    if body.contains("token_sets::") {
        out.push_str("use crate::generated::kinds::token_sets;\n");
    }
    out.push_str(&body);
    Ok(out)
}

fn documentation(out: &mut String, docs: &[String]) -> std::fmt::Result {
    out.push('\n');
    for line in docs {
        writeln!(out, "/// {line}")?;
    }
    Ok(())
}

fn node_view(out: &mut String, description: &Description, node: &Node) -> Result<(), ViewError> {
    let name = &node.name;
    documentation(out, &node.docs)?;
    if let Some(rule) = &node.rule {
        if !node.docs.is_empty() {
            out.push_str("///\n");
        }
        writeln!(out, "/// ```text\n/// {name} = {rule}\n/// ```")?;
    }
    writeln!(
        out,
        "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub struct {name}<'t>(SyntaxNode<'t>);

        impl<'t> TypedNode<'t> for {name}<'t> {{
            fn can_cast(kind: SyntaxKind) -> bool {{
                kind == SyntaxKind::{name}
            }}

            fn cast(node: SyntaxNode<'t>) -> Option<Self> {{
                Self::can_cast(node.kind()).then_some(Self(node))
            }}

            fn syntax(self) -> SyntaxNode<'t> {{
                self.0
            }}
        }}"
    )?;
    let Some(rule) = &node.rule else {
        return Ok(());
    };
    let roles = roles(description, rule)?;
    if roles.is_empty() {
        return Ok(());
    }
    writeln!(out, "\nimpl<'t> {name}<'t> {{")?;
    for role in &roles {
        accessor(out, description, role)?;
    }
    out.push_str("}\n");
    Ok(())
}

fn accessor(out: &mut String, description: &Description, role: &Role) -> std::fmt::Result {
    let Role {
        name,
        target,
        repeats,
        after,
        before,
    } = role;
    let is_token = matches!(description.sort(target), Some(Sort::Token | Sort::Set));
    let what = if is_token {
        description
            .kinds(target)
            .iter()
            .map(|kind| match description.spelling(kind) {
                Some(spelling) => format!("`{spelling}`"),
                None => format!("[`{kind}`](SyntaxKind::{kind})"),
            })
            .collect::<Vec<_>>()
            .join(", ")
    } else {
        format!("[`{target}`]")
    };
    let after = after.as_ref().map_or_else(
        || "None".to_owned(),
        |after| format!("Some({})", anchor(description, after)),
    );
    let before: Vec<_> = before
        .iter()
        .map(|before| anchor(description, before))
        .collect();
    let place = format!("{after}, &[{}]", before.join(", "));
    let (doc, returned, call) = match (is_token, repeats) {
        (true, true) => (
            format!("Each token of the role `{name}`: {what}."),
            "TypedTokens<'t>".to_owned(),
            format!("ast::tokens(self.0, {}, {place})", set(description, target)),
        ),
        (true, false) => (
            format!("The token of the role `{name}`: {what}."),
            "Option<SyntaxToken<'t>>".to_owned(),
            format!(
                "ast::tokens(self.0, {}, {place}).next()",
                set(description, target)
            ),
        ),
        (false, true) => (
            format!("Each {what} of the role `{name}`."),
            format!("TypedNodes<'t, {target}<'t>>"),
            format!("ast::nodes(self.0, {place})"),
        ),
        (false, false) => (
            format!("The {what} of the role `{name}`."),
            format!("Option<{target}<'t>>"),
            format!("ast::nodes(self.0, {place}).next()"),
        ),
    };
    writeln!(
        out,
        "\n/// {doc}\npub fn {name}(self) -> {returned} {{ {call} }}"
    )
}

/// A constant for the kinds of token that a name stands for.
fn set(description: &Description, name: &str) -> String {
    if description.sort(name) == Some(Sort::Set) {
        format!("token_sets::{}", constant_name(name))
    } else {
        format!("const {{ TokenSet::new(&[SyntaxKind::{name}]) }}")
    }
}

fn anchor(description: &Description, Anchor { target, nth }: &Anchor) -> String {
    format!(
        "Anchor {{ kinds: {}, nth: {nth} }}",
        set(description, target)
    )
}

fn choice_view(out: &mut String, description: &Description, choice: &Choice) -> std::fmt::Result {
    let name = &choice.name;
    documentation(out, &choice.docs)?;
    writeln!(
        out,
        "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\npub enum {name}<'t> {{"
    )?;
    for member in &choice.members {
        writeln!(out, "/// [`{member}`]\n{member}({member}<'t>),")?;
    }
    let kinds: Vec<_> = description
        .kinds(name)
        .iter()
        .map(|kind| format!("SyntaxKind::{kind}"))
        .collect();
    writeln!(
        out,
        "}}

        impl<'t> TypedNode<'t> for {name}<'t> {{
            fn can_cast(kind: SyntaxKind) -> bool {{
                matches!(kind, {})
            }}

            fn cast(node: SyntaxNode<'t>) -> Option<Self> {{",
        kinds.join(" | ")
    )?;
    for (index, member) in choice.members.iter().enumerate() {
        let or = if index == 0 { "" } else { ".or_else(||" };
        let end = if index == 0 { "" } else { ")" };
        write!(out, "{or}{member}::cast(node).map(Self::{member}){end}")?;
    }
    out.push_str("}\n\nfn syntax(self) -> SyntaxNode<'t> {\nmatch self {\n");
    for member in &choice.members {
        writeln!(out, "Self::{member}(view) => view.syntax(),")?;
    }
    out.push_str("}\n}\n}\n");
    Ok(())
}
