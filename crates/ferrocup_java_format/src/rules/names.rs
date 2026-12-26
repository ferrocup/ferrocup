//! A name of a module or of what it names, which can go over several lines.
//! `docs/design/format-style.md` has the layout, under "Modules".

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode};

use super::{add, children, first_token};
use crate::formatter::Formatter;

/// Lays out a name that breaks before its dots when it does not fit, at the indentation of the
/// container that it is in.
///
/// Where a part is written like the name of a type, what is up to it and the part after it fill the
/// lines. Every other dot has a line break before it when one has, but for the dots after a short
/// start.
pub(super) fn breaking<'t>(f: &mut Formatter<'t>, name: SyntaxNode<'t>) {
    f.comments_before(name.first_token());
    let parts: Vec<_> = children(name).collect();
    // A name is every second part.
    let names: Vec<_> = parts
        .iter()
        .step_by(2)
        .map(|part| first_token(*part).text())
        .collect();
    let (filled, rest) = parts.split_at(
        filled(&names)
            .saturating_mul(2)
            .saturating_sub(1)
            .min(parts.len()),
    );
    let joined = if filled.is_empty() {
        joined(
            names.iter().map(|name| name.chars().count()),
            f.continuation(),
        )
    } else {
        0
    };
    f.group(|f| {
        if !filled.is_empty() {
            f.fill(|f| add_parts(f, filled, 0));
        }
        add_parts(f, rest, joined);
    });
}

/// How many names go up to the type and the one after it, or none when no name is that of a type.
///
/// None is either after a name such as `aB`, or after a constant that a package follows.
pub(super) fn filled(names: &[&str]) -> usize {
    let mut has_constant = false;
    for (index, name) in names.iter().enumerate() {
        match Written::of(name) {
            Written::Type => {
                let rest = names.iter().skip(index);
                let types = rest.take_while(|name| Written::of(name) == Written::Type);
                return (index + types.count() + 1).min(names.len());
            }
            Written::Constant => has_constant = true,
            Written::Member => return 0,
            Written::Package if has_constant => return 0,
            Written::Package => {}
        }
    }
    0
}

/// Whether a name is written like that of a type.
pub(super) fn is_type(name: &str) -> bool {
    Written::of(name) == Written::Type
}

/// How many of the dots keep the name after them on their line, because so little is before them.
///
/// The widths that end at each dot, added up, have to fit in a continuation and the dot after it. The
/// reference formatter was seen to do that at an indent of 2 and of 4.
pub(super) fn joined(widths: impl Iterator<Item = usize>, continuation: usize) -> usize {
    let (mut width, mut sum) = (0_usize, 0_usize);
    let is_little = |part: &usize| {
        width = width.saturating_add(*part).saturating_add(1);
        sum = sum.saturating_add(width);
        sum <= continuation.saturating_add(1)
    };
    widths.take_while(is_little).count()
}

/// Adds parts of a name, with a place for a line break before each dot but the first `joined`.
fn add_parts<'t>(f: &mut Formatter<'t>, parts: &[SyntaxElement<'t>], joined: usize) {
    let mut joined = joined;
    for part in parts {
        if part.kind() == SyntaxKind::Dot {
            if joined == 0 {
                f.comments_joined(first_token(*part));
                f.soft_line();
            }
            joined = joined.saturating_sub(1);
        }
        add(f, *part);
    }
}

/// What a part of a name is written like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Written {
    /// `Type` or `T`.
    Type,
    /// `CONSTANT`.
    Constant,
    /// `aMember`.
    Member,
    /// `package`, or anything with no case.
    Package,
}

impl Written {
    fn of(name: &str) -> Self {
        let has_uppercase = name.contains(char::is_uppercase);
        let has_lowercase = name.contains(char::is_lowercase);
        let first = name
            .chars()
            .find(|letter| letter.is_uppercase() || letter.is_lowercase());
        match first {
            Some(first) if first.is_uppercase() => {
                if has_lowercase || name.chars().count() == 1 {
                    Self::Type
                } else {
                    Self::Constant
                }
            }
            _ if has_uppercase => Self::Member,
            _ => Self::Package,
        }
    }
}
