//! Modifiers and annotations. `docs/design/format-style.md` has the layout, under "Annotations and
//! modifiers".
//!
//! The annotations before the first keyword of a declaration are placed as the declaration asks. The
//! ones after a keyword are on its line.

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken, SyntaxTree};

use super::lists::{annotation_arguments, argument_with_name};
use super::variables::value_after;
use super::{add, children, first_token, last_token};
use crate::document::IndentKind;
use crate::formatter::{EmptyLine, Formatter};

/// The modifiers of a declaration, in two parts.
#[derive(Debug)]
pub(super) struct Modifiers<'t> {
    /// The annotations before the first keyword that the declaration places.
    placed: Vec<SyntaxElement<'t>>,
    /// The first keyword, and what is after it. A line can break after an annotation.
    rest: Vec<SyntaxElement<'t>>,
    /// The annotations on the line of the type, which are taken for a part of it.
    of_type: Vec<SyntaxElement<'t>>,
}

impl<'t> Modifiers<'t> {
    /// The modifiers of a declaration whose type is after them. Some annotations right before that
    /// are taken for a part of the type.
    pub(super) fn before_type(f: &Formatter<'t>, modifiers: SyntaxElement<'t>) -> Self {
        let mut parts = Self::before_name(modifiers);
        let all = if parts.rest.is_empty() {
            &mut parts.placed
        } else {
            &mut parts.rest
        };
        let is_of_type = |part: &&SyntaxElement<'t>| is_of_type(f, **part);
        let count = all.iter().rev().take_while(is_of_type).count();
        parts.of_type = all.split_off(all.len() - count);
        parts
    }

    /// The modifiers of a declaration that has no type.
    pub(super) fn before_name(modifiers: SyntaxElement<'t>) -> Self {
        let mut placed: Vec<_> = modifiers.node().into_iter().flat_map(children).collect();
        let annotations = placed.iter().take_while(|part| is_annotation(part));
        let rest = placed.split_off(annotations.count());
        Self {
            placed,
            rest,
            of_type: Vec::new(),
        }
    }

    /// The annotations that are taken for a part of the type. Nothing above adds them: the declaration
    /// adds them with its type, in [`with_type`].
    pub(super) fn of_type(modifiers: Option<&Self>) -> &[SyntaxElement<'t>] {
        modifiers.map_or(&[], |modifiers| &modifiers.of_type)
    }

    /// Whether the declaration has annotations to place.
    pub(super) fn are_placed(&self) -> bool {
        !self.placed.is_empty()
    }

    /// Whether an annotation has an argument.
    pub(super) fn have_arguments(&self) -> bool {
        let mut parts = self.placed.iter().chain(&self.rest).chain(&self.of_type);
        parts.any(|part| has_arguments(*part))
    }

    /// Adds each annotation to place on a line of its own, and the rest on the line of `next`, which
    /// is what the modifiers are before.
    pub(super) fn on_lines(&self, f: &mut Formatter<'t>, next: SyntaxToken<'t>) {
        let mut rest = self.rest.iter().chain(&self.of_type);
        let next = rest.next().map_or(next, |part| first_token(*part));
        let after = self.placed.iter().skip(1).map(|part| first_token(*part));
        for (annotation, next) in self.placed.iter().zip(after.chain([next])) {
            add(f, *annotation);
            f.line_break_before(next, EmptyLine::Never);
        }
        self.add_rest(f);
    }

    /// Adds all of them on the line of what is after them.
    pub(super) fn on_the_line(&self, f: &mut Formatter<'t>) {
        spaced(f, &self.placed, Formatter::space);
        self.add_rest(f);
    }

    /// Adds the annotations to place and a line element after them, for a group of the caller around
    /// the declaration. When they do not fit on one line, or a comment breaks it, there is one to a
    /// line. Gives whether a comment ends the line of the last one.
    pub(super) fn on_one_line(&self, f: &mut Formatter<'t>) -> bool {
        f.group(|f| self.add_placed(f));
        let ends_in_comment = f.ends_in_comment();
        f.line();
        self.add_rest(f);
        ends_in_comment
    }

    /// The same for a parameter, which it does not start a line for.
    pub(super) fn before_parameter(&self, f: &mut Formatter<'t>) {
        f.group(|f| self.add_placed(f));
        f.line();
        self.add_rest(f);
    }

    fn add_placed(&self, f: &mut Formatter<'t>) {
        for (index, annotation) in self.placed.iter().enumerate() {
            if index > 0 {
                f.line();
            }
            add(f, *annotation);
        }
    }

    fn add_rest(&self, f: &mut Formatter<'t>) {
        if let Some(first) = self.rest.first() {
            f.comments_before(first_token(*first));
        }
        // A comment can break the lines, and those would then not be the same the next time.
        let has_comments = self
            .rest
            .last()
            .is_some_and(|last| f.has_comments_before(token_after(*last)));
        if self.rest.iter().any(is_annotation) && !has_comments {
            f.fill(|f| spaced(f, &self.rest, Formatter::line));
        } else {
            spaced(f, &self.rest, Formatter::space);
        }
    }
}

/// Adds the annotations that are taken for a part of a type, and the type as `contents` adds it. A line
/// can break between them.
pub(super) fn with_type<'t>(
    f: &mut Formatter<'t>,
    of_type: &[SyntaxElement<'t>],
    contents: impl FnOnce(&mut Formatter<'t>),
) {
    if of_type.is_empty() {
        return contents(f);
    }
    f.group(|f| {
        joined(f, of_type, Formatter::space);
        f.line();
        contents(f);
    });
}

/// The first token of a type with the annotations that are taken for a part of it.
pub(super) fn first_of_type<'t>(
    of_type: &[SyntaxElement<'t>],
    declared_type: SyntaxElement<'t>,
) -> SyntaxToken<'t> {
    first_token(*of_type.first().unwrap_or(&declared_type))
}

/// Adds modifiers with a space after each, or what `after_annotation` adds after an annotation.
fn spaced<'t>(
    f: &mut Formatter<'t>,
    parts: &[SyntaxElement<'t>],
    after_annotation: fn(&mut Formatter<'t>),
) {
    joined(f, parts, after_annotation);
    if let Some(last) = parts.last() {
        after(f, last, after_annotation);
    }
}

/// Adds the same with nothing after the last.
fn joined<'t>(
    f: &mut Formatter<'t>,
    parts: &[SyntaxElement<'t>],
    after_annotation: fn(&mut Formatter<'t>),
) {
    // Each annotation is by itself, and the keywords between two are together.
    let runs = parts.chunk_by(|one, next| !is_annotation(one) && !is_annotation(next));
    let mut previous = None;
    for run in runs {
        if let Some(previous) = previous {
            after(f, previous, after_annotation);
        }
        match run {
            [annotation] if is_annotation(annotation) => add(f, *annotation),
            keywords => {
                let keywords: Vec<_> = keywords.iter().filter_map(|part| part.token()).collect();
                f.keywords(&keywords);
            }
        }
        previous = run.last();
    }
}

/// Adds what is after a modifier.
fn after<'t>(
    f: &mut Formatter<'t>,
    part: &SyntaxElement<'t>,
    after_annotation: fn(&mut Formatter<'t>),
) {
    if is_annotation(part) {
        after_annotation(f);
    } else {
        f.space();
    }
}

/// The token after a modifier that the grammar reads.
fn token_after(part: SyntaxElement<'_>) -> SyntaxToken<'_> {
    let last = last_token(part);
    std::iter::successors(last.next(), |token| token.next())
        .find(|token| !token.is_skipped())
        .unwrap_or(last)
}

fn is_annotation(part: &SyntaxElement<'_>) -> bool {
    part.kind() == SyntaxKind::Annotation
}

/// Lays out modifiers that no declaration places, on one line.
pub(super) fn modifiers<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let parts: Vec<_> = children(node).collect();
    joined(f, &parts, Formatter::space);
}

/// Lays out an annotation. When its name does not fit, it breaks before a `.`, with as many parts of it
/// to a line as fit. An only argument that is neither named nor an array then breaks with the name.
pub(super) fn annotation<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let mut children = children(node);
    let (Some(at), Some(name)) = (children.next(), children.next()) else {
        return;
    };
    let arguments = children.next().filter(|part| !f.is_removed(*part));
    add(f, at);
    // A comment in the name breaks the line.
    f.comments_before(first_token(name));
    // Another comment can break the lines too, and those would then not be the same the next time.
    let is_whole =
        !name.node().is_some_and(is_qualified) || f.has_comments_before(last_token(name));
    if is_whole {
        f.indent(IndentKind::Continuation, |f| add(f, name));
    } else if let Some(arguments) = arguments.and_then(only_plain_argument)
        && !f.has_comments_before(arguments.first_token())
    {
        f.start_group();
        f.start_indent(IndentKind::Continuation);
        f.indent(IndentKind::Continuation, |f| filled_name(f, name));
        return argument_with_name(f, arguments);
    } else {
        f.group(|f| f.indent(IndentKind::Continuation, |f| filled_name(f, name)));
    }
    if let Some(arguments) = arguments {
        add(f, arguments);
    }
}

fn is_qualified(name: SyntaxNode<'_>) -> bool {
    children(name).any(|part| part.kind() == SyntaxKind::Dot)
}

/// The arguments of an annotation when there is one, which is neither named nor an array.
fn only_plain_argument(arguments: SyntaxElement<'_>) -> Option<SyntaxNode<'_>> {
    let arguments = arguments.node()?;
    let mut kinds = arguments.children().map(SyntaxNode::kind);
    let is_plain = !matches!(
        kinds.next()?,
        SyntaxKind::ElementPair | SyntaxKind::ElementArray
    );
    (is_plain && kinds.next().is_none()).then_some(arguments)
}

/// Adds a name that breaks before a `.` when the next part does not fit.
fn filled_name<'t>(f: &mut Formatter<'t>, name: SyntaxElement<'t>) {
    f.fill(|f| {
        for part in name.node().into_iter().flat_map(children) {
            if part.kind() == SyntaxKind::Dot {
                f.soft_line();
            }
            add(f, part);
        }
    });
}

/// Lays out the arguments of an annotation.
///
/// They go one to a line when they do not fit, and when there are several and one gives an array. An
/// array that is the only argument keeps its braces beside the parentheses.
pub(super) fn arguments<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let arguments: Vec<_> = node.children().collect();
    if let [array] = arguments.as_slice()
        && array.kind() == SyntaxKind::ElementArray
    {
        children(node).for_each(|part| add(f, part));
        return;
    }
    let gives_array = |argument: &SyntaxNode<'t>| {
        let mut values = argument.children();
        argument.kind() == SyntaxKind::ElementPair
            && values.any(|value| value.kind() == SyntaxKind::ElementArray)
    };
    let is_broken = arguments.len() > 1 && arguments.iter().any(gives_array);
    annotation_arguments(f, node, is_broken);
}

/// Lays out an argument of an annotation with its name.
pub(super) fn pair<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let mut children = children(node);
    if let (Some(name), Some(equals), Some(value)) =
        (children.next(), children.next(), children.next())
    {
        add(f, name);
        f.space();
        add(f, equals);
        value_after(f, value);
    }
}

/// Whether an annotation has an argument, as `@A(1)` does and `@A()` does not.
fn has_arguments(annotation: SyntaxElement<'_>) -> bool {
    let mut children = annotation.node().into_iter().flat_map(SyntaxNode::children);
    children.any(|child| {
        child.kind() == SyntaxKind::AnnotationArguments && child.children().next().is_some()
    })
}

/// The annotations that the reference formatter takes for a part of the type after them. It goes by
/// the import, because only the declaration of an annotation says what it can be on. The cases
/// `annotations/type-use*` show which.
const OF_TYPE: [&str; 4] = [
    "org.jspecify.annotations.Nullable",
    "org.jspecify.annotations.NonNull",
    "org.checkerframework.checker.nullness.qual.Nullable",
    "org.checkerframework.checker.nullness.qual.NonNull",
];

/// The simple names of those annotations that a file imports by their names.
pub(crate) fn imported_of_type(tree: &SyntaxTree) -> Vec<&'static str> {
    let imports = tree.root().children().take_while(|child| {
        matches!(
            child.kind(),
            SyntaxKind::PackageDecl | SyntaxKind::ImportDecl
        )
    });
    let names = imports.filter_map(|import| {
        let parts: Vec<_> = children(import).collect();
        // Neither a static import nor one of a whole package.
        let [_, SyntaxElement::Node(name), _] = parts.as_slice() else {
            return None;
        };
        let known = OF_TYPE.into_iter().find(|known| is_name(*name, known))?;
        known.rsplit('.').next()
    });
    names.collect()
}

/// Whether a name is `known`, wherever it has whitespace or comments.
fn is_name(name: SyntaxNode<'_>, known: &str) -> bool {
    let mut rest = Some(known);
    for part in children(name) {
        let text = first_token(part).text();
        rest = rest.and_then(|rest| rest.strip_prefix(text));
    }
    rest == Some("")
}

/// Whether an annotation is taken for a part of the type after it.
pub(super) fn is_of_type(f: &Formatter<'_>, annotation: SyntaxElement<'_>) -> bool {
    let name = annotation.node().and_then(|node| node.children().next());
    let mut parts = name.into_iter().flat_map(children);
    match (parts.next(), parts.next()) {
        (Some(name), None) => f.is_of_type(first_token(name).text()),
        _ => false,
    }
}
