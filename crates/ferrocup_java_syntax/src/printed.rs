//! The printed form of a tree, which tests compare.

use std::fmt;

use crate::{ChildrenWithTokens, SyntaxElement, SyntaxNode, SyntaxTree};

/// Writes a line for each node and each token, indented by its depth: its kind, `!` after it for a
/// node that holds an error, its range, and the text of a token.
pub(crate) fn print(tree: &SyntaxTree, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    // The nodes that are open, each with the part of it that is not written yet.
    let mut open = vec![line(f, 0, tree.root())?];
    while let Some(rest) = open.last_mut() {
        match rest.next() {
            Some(SyntaxElement::Node(node)) => {
                let children = line(f, open.len(), node)?;
                open.push(children);
            }
            Some(SyntaxElement::Token(token)) => {
                indent(f, open.len())?;
                writeln!(f, "{token:?}")?;
            }
            None => {
                open.pop();
            }
        }
    }
    Ok(())
}

/// Writes the line of a node, and gives what is inside it.
fn line<'t>(
    f: &mut fmt::Formatter<'_>,
    depth: usize,
    node: SyntaxNode<'t>,
) -> Result<ChildrenWithTokens<'t>, fmt::Error> {
    indent(f, depth)?;
    writeln!(f, "{node:?}")?;
    Ok(node.children_with_tokens())
}

fn indent(f: &mut fmt::Formatter<'_>, depth: usize) -> fmt::Result {
    // A width given to a format has at most 16 bits, and a tree may be deeper.
    for _ in 0..depth {
        f.write_str("  ")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Indent(usize);

    impl fmt::Display for Indent {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            indent(f, self.0)
        }
    }

    #[test]
    fn an_indent_has_no_limit() {
        for depth in [0, 1, 40_000] {
            assert_eq!(Indent(depth).to_string(), " ".repeat(2 * depth));
        }
    }
}
