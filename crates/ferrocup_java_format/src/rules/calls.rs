//! Calls, fields and what else can follow each other in a chain, and the creation of objects.
//! `docs/design/format-style.md` has the layout, under "Calls and chains".

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode};

use ferrocup_text::text_width;

use super::lambdas::has_block;
use super::lists::{self, Hanging, flat_width, is_condition};
use super::names::{filled, is_type, joined};
use super::{add, children, first_token};
use crate::document::{GroupId, IndentKind};
use crate::formatter::{Formatter, is_followed_by_a_line_comment, is_parted_by_a_line_comment};

/// The methods whose call stays with what is before it.
const STAYING: [&str; 3] = ["stream", "parallelStream", "toBuilder"];

/// How many letters the name of a call has at most for its only argument to stay on its line.
const SHORT_NAME: usize = 4;

/// Lays out parts with nothing between them, such as a call with nothing before it, a name, or a step by
/// itself. The [`chain`] has the layout of what is between the steps.
pub(super) fn in_order<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    children(node).for_each(|part| add(f, part));
}

/// Lays out `new A(b) { }`.
pub(super) fn creation<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let hanging = if class_body_of(node).is_some() {
        Hanging::ExpressionsFromLine
    } else if is_condition(node) || is_kept_in_condition(node) {
        Hanging::None
    } else {
        Hanging::All
    };
    created_object(f, node, hanging);
    class_body(f, node);
}

/// Adds `new A(b)`, or a call such as `a(b)`.
fn created_object<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>, hanging: Hanging) {
    let mut follows_keyword = false;
    for part in children(node) {
        if follows_keyword {
            f.space();
        }
        follows_keyword = part.kind() == SyntaxKind::NewKw;
        match part {
            SyntaxElement::Node(list) if list.kind() == SyntaxKind::TypeArguments => {
                f.indent(IndentKind::Continuation, |f| filled_types(f, list));
            }
            SyntaxElement::Node(list) if list.kind() == SyntaxKind::Arguments => {
                lists::arguments(f, list, hanging);
            }
            SyntaxElement::Node(body) if body.kind() == SyntaxKind::ClassBody => {}
            _ => add(f, part),
        }
    }
}

/// Adds the body of the anonymous class of a `new A(b) { }`.
fn class_body<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    if let Some(body) = class_body_of(node) {
        f.space();
        f.node(body);
    }
}

fn class_body_of(created: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let last = created.children().last();
    last.filter(|last| last.kind() == SyntaxKind::ClassBody)
}

/// Lays out `A.class`, whose dots break as those of a chain when it is only names.
pub(super) fn class_literal<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let (root, links) = of_class_literal(node);
    let chain = Chain::new(f, root, links, false);
    f.comments_before(node.first_token());
    let staying = chain.start(f);
    let first = chain.add_root(f);
    chain.finish(f, &staying, first);
}

/// Lays out what follows its start in steps, such as `a.b(c)[d].e()`.
///
/// The object that `a.new B()` is created in is a chain of its own, inside the one that goes on after
/// it. They are laid out in a loop, because there can be any number of them.
pub(super) fn chain<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let mut parts = children(node);
    let Some(SyntaxElement::Node(start)) = parts.next() else {
        return;
    };
    let mut steps: Vec<_> = parts.filter_map(SyntaxElement::node).collect();
    f.comments_before(node.first_token());
    // Nothing comes after the name of a method.
    let Some(method) = steps.pop_if(|last| last.kind() == SyntaxKind::MethodRefStep) else {
        return chains(
            f,
            start,
            steps,
            is_condition(node) || is_kept_in_condition(node),
        );
    };
    f.group(|f| {
        f.indent(IndentKind::Continuation, |f| {
            chains(f, start, steps, false);
            f.comments_joined(method.first_token());
            f.soft_line();
            method_name(f, method);
        });
    });
}

/// Adds the `::` of a method reference and what comes after it.
fn method_name<'t>(f: &mut Formatter<'t>, step: SyntaxNode<'t>) {
    for part in children(step) {
        match part {
            SyntaxElement::Node(list) if list.kind() == SyntaxKind::TypeArguments => {
                f.indent(IndentKind::Continuation, |f| filled_types(f, list));
            }
            _ => add(f, part),
        }
    }
}

/// Adds a chain without a method reference at its end. `is_condition` says whether it is all that is in the
/// parentheses after a keyword.
fn chains<'t>(
    f: &mut Formatter<'t>,
    start: SyntaxNode<'t>,
    steps: Vec<SyntaxNode<'t>>,
    is_condition: bool,
) {
    let (mut root, mut links) = if start.kind() == SyntaxKind::ClassLiteralExpr {
        of_class_literal(start)
    } else {
        (Root::of(start), Vec::new())
    };
    let mut chains = Vec::new();
    for step in steps {
        match step.kind() {
            SyntaxKind::IndexStep | SyntaxKind::PostfixStep => match links.last_mut() {
                Some(link) => link.suffixes.push(step),
                None => root.suffixes.push(step),
            },
            SyntaxKind::NewStep => {
                let links = std::mem::take(&mut links);
                chains.push(Chain::new(f, root, links, is_condition));
                root = Root::of(step);
            }
            _ => links.push(Link::of(step)),
        }
    }
    chains.push(Chain::new(f, root, links, is_condition));

    // For each chain that is started, the group that its start gives.
    let mut staying = Vec::new();
    for chain in chains.iter().rev() {
        staying.push(if chain.root.has_body {
            Vec::new()
        } else {
            chain.start(f)
        });
        if chain.root.is_step() {
            f.start_group();
        }
    }
    for chain in &chains {
        let first = chain.add_root(f);
        let mut staying = staying.pop().unwrap_or_default();
        if chain.root.has_body {
            staying = chain.start(f);
        }
        chain.finish(f, &staying, first);
    }
}

/// `A.b.C.class` as a chain. With any other type, it is what a chain starts with.
fn of_class_literal(node: SyntaxNode<'_>) -> (Root<'_>, Vec<Link<'_>>) {
    let mut parts = children(node);
    let mut root = Root::of(node);
    let mut links = Vec::new();
    let Some(SyntaxElement::Node(class)) = parts.next() else {
        return (root, links);
    };
    let is_name = |part: SyntaxNode<'_>| children(part).count() == 1;
    if class.kind() != SyntaxKind::ClassType || !class.children().all(is_name) {
        return (root, links);
    }
    let mut parts = children(class).chain(parts);
    root.element = parts.next();
    while let Some(dot) = parts.next() {
        let parts = [Some(dot), parts.next()].into_iter().flatten().collect();
        links.push(Link::with_parts(parts));
    }
    (root, links)
}

/// What a chain starts with.
struct Root<'t> {
    element: Option<SyntaxElement<'t>>,
    suffixes: Vec<SyntaxNode<'t>>,
    /// Whether it creates an object of an anonymous class.
    has_body: bool,
    /// Which lambda stays on its line.
    hanging: Hanging,
}

impl<'t> Root<'t> {
    fn of(node: SyntaxNode<'t>) -> Self {
        let created = if node.kind() == SyntaxKind::NewStep {
            node.children().last()
        } else {
            Some(node)
        };
        let hanging = if node.kind() == SyntaxKind::NewExpr {
            Hanging::ExpressionsFromLine
        } else {
            Hanging::Expressions
        };
        Self {
            element: Some(SyntaxElement::Node(node)),
            suffixes: Vec::new(),
            has_body: created.is_some_and(|created| {
                created.kind() == SyntaxKind::NewExpr && class_body_of(created).is_some()
            }),
            hanging,
        }
    }

    fn kind(&self) -> Option<SyntaxKind> {
        self.element.map(SyntaxElement::kind)
    }

    /// Whether it follows the object that it is created in.
    fn is_step(&self) -> bool {
        self.kind() == Some(SyntaxKind::NewStep)
    }

    /// The name that it is, or what stands for one.
    fn name(&self) -> Option<&'t str> {
        let element = self.element?;
        match element {
            SyntaxElement::Node(node)
                if !matches!(
                    node.kind(),
                    SyntaxKind::NameExpr
                        | SyntaxKind::ThisExpr
                        | SyntaxKind::SuperExpr
                        | SyntaxKind::ClassTypePart
                ) =>
            {
                None
            }
            _ => self
                .suffixes
                .is_empty()
                .then(|| first_token(element).text()),
        }
    }

    fn is_this(&self) -> bool {
        matches!(
            self.kind(),
            Some(SyntaxKind::ThisExpr | SyntaxKind::SuperExpr)
        )
    }

    /// Whether it is a call that nothing but a `.` follows.
    fn is_call(&self) -> bool {
        self.kind() == Some(SyntaxKind::CallExpr) && self.suffixes.is_empty()
    }

    /// Whether the first `.` after it can stay on its line in a chain that ends in its only call.
    fn can_fill(&self) -> bool {
        self.has_body
            || !matches!(
                self.kind(),
                Some(
                    SyntaxKind::NewExpr
                        | SyntaxKind::NewStep
                        | SyntaxKind::LiteralExpr
                        | SyntaxKind::ParenExpr
                        | SyntaxKind::CastExpr
                )
            )
    }
}

/// A `.` and what it is before, with the indexes after that.
struct Link<'t> {
    /// The `.` and the name.
    parts: Vec<SyntaxElement<'t>>,
    type_arguments: Option<SyntaxNode<'t>>,
    arguments: Option<SyntaxNode<'t>>,
    suffixes: Vec<SyntaxNode<'t>>,
    /// Which lambda stays on its line.
    hanging: Hanging,
}

impl<'t> Link<'t> {
    fn with_parts(parts: Vec<SyntaxElement<'t>>) -> Self {
        Self {
            parts,
            type_arguments: None,
            arguments: None,
            suffixes: Vec::new(),
            hanging: Hanging::Expressions,
        }
    }

    fn of(step: SyntaxNode<'t>) -> Self {
        let mut link = Self::with_parts(Vec::new());
        for part in children(step) {
            match part {
                SyntaxElement::Node(list) if list.kind() == SyntaxKind::Arguments => {
                    link.arguments = Some(list);
                }
                SyntaxElement::Node(list) if list.kind() == SyntaxKind::TypeArguments => {
                    link.type_arguments = Some(list);
                }
                _ => link.parts.push(part),
            }
        }
        link
    }

    fn name(&self) -> &'t str {
        self.parts
            .last()
            .map_or("", |name| first_token(*name).text())
    }

    /// Whether it is a call that no index follows, because one with an index is like a field.
    fn is_call(&self) -> bool {
        self.arguments.is_some() && self.suffixes.is_empty()
    }

    /// Whether it calls one of the [`STAYING`] methods.
    fn is_staying(&self) -> bool {
        self.is_call() && STAYING.contains(&self.name())
    }

    /// Whether its only argument is a lambda with a block.
    fn gives_block(&self) -> bool {
        self.arguments.is_some_and(only_gives_block)
    }

    /// The width that it has on one line, without the `.`, if that is at most `most`.
    fn width(&self, f: &Formatter<'t>, most: usize) -> Option<usize> {
        let lists = [self.type_arguments, self.arguments].into_iter().flatten();
        let lists = lists.chain(self.suffixes.iter().copied());
        width(f, self.parts.iter().skip(1).copied(), lists, most)
    }

    /// Adds the comments before the `.` that stay on the line of what is before them.
    fn comments_joined(&self, f: &mut Formatter<'t>) {
        if let Some(dot) = self.parts.first() {
            f.comments_joined(first_token(*dot));
        }
    }

    /// Adds a place where a line can break before the `.`.
    fn add_line(&self, f: &mut Formatter<'t>) {
        self.comments_joined(f);
        f.soft_line();
    }

    /// Adds the `.` and the name. With type arguments, those are a group with the name, which goes to a
    /// line of its own when that does not fit. The group is given.
    fn add_name(&self, f: &mut Formatter<'t>) -> Option<GroupId> {
        let (Some(dot), Some(list)) = (self.parts.first(), self.type_arguments) else {
            self.parts.iter().for_each(|part| add(f, *part));
            return None;
        };
        f.comments_before(first_token(*dot));
        let group = f.start_group();
        add(f, *dot);
        f.indent_if_broken(group, |f| {
            filled_types(f, list);
            if let Some(name) = self.parts.get(1) {
                f.comments_joined(first_token(*name));
            }
            f.soft_line();
            self.parts.iter().skip(1).for_each(|part| add(f, *part));
        });
        f.end();
        Some(group)
    }

    /// Adds what `contents` adds of a link from its `.` on, where a comment between the `.` and the name
    /// does not break the group around them, so that the `.` stays on the line of the names before it.
    fn after_dot<R>(
        &self,
        f: &mut Formatter<'t>,
        contents: impl FnOnce(&mut Formatter<'t>) -> R,
    ) -> R {
        let dot = self.parts.first().map(|part| first_token(*part));
        let after = dot.and_then(|dot| {
            std::iter::successors(dot.next(), |token| token.next())
                .find(|token| !token.is_skipped())
        });
        // Or one on a line of its own right before the name, after type arguments.
        let name = self.parts.get(1..).and_then(|parts| parts.last());
        let is_before_name = name.is_some_and(|name| {
            let name = first_token(*name);
            let before = std::iter::successors(name.previous(), |token| token.previous())
                .find(|token| !token.is_skipped());
            is_parted_by_a_line_comment(name) && !before.is_some_and(is_followed_by_a_line_comment)
        });
        if !is_before_name && !after.is_some_and(|after| f.has_comments_before(after)) {
            return contents(f);
        }
        f.hanging(false, |f| {
            f.end_first_line();
            contents(f)
        })
    }

    /// Adds the `.` and the name in a group, so that they go to the next line when they do not fit, or
    /// when `tie` is broken. Gives that group and the one of the name.
    fn add_apart(&self, f: &mut Formatter<'t>, tie: Option<GroupId>) -> (GroupId, Option<GroupId>) {
        let add_name = |f: &mut Formatter<'t>| {
            self.add_line(f);
            self.after_dot(f, |f| self.add_name(f))
        };
        match tie {
            Some(tie) => f.group_breaking_with(tie, add_name),
            None => f.group(add_name),
        }
    }

    /// Adds all of it in a group, so that it goes to the next line when it does not fit, or when `tie` is
    /// broken. With `is_joined` it stays on its line. Gives the group of what follows the `.`, which is
    /// broken when that has several lines.
    fn add_whole(&self, f: &mut Formatter<'t>, tie: Option<GroupId>, is_joined: bool) -> GroupId {
        let add_link = |f: &mut Formatter<'t>| {
            if !is_joined {
                self.add_line(f);
            }
            // One on a line of its own is not one of the lines of what follows it.
            if let Some(dot) = self.parts.first() {
                f.comments_before(first_token(*dot));
            }
            let (lines, ()) = self.after_dot(f, |f| {
                f.group(|f| {
                    let name = self.add_name(f);
                    self.add_rest(f, name);
                })
            });
            lines
        };
        let (_, lines) = match tie {
            Some(tie) => f.group_breaking_with(tie, add_link),
            None => f.group(add_link),
        };
        lines
    }

    /// Adds what follows the name, whose group [`add_name`](Self::add_name) gave.
    fn add_rest(&self, f: &mut Formatter<'t>, name: Option<GroupId>) {
        self.add_arguments(f, name);
        suffixes(f, &self.suffixes);
    }

    fn add_arguments(&self, f: &mut Formatter<'t>, name: Option<GroupId>) {
        if let Some(name) = name {
            f.start_indent_if_broken(name);
        }
        if let Some(arguments) = self.arguments {
            lists::arguments(f, arguments, self.hanging);
        }
        if name.is_some() {
            f.end();
        }
    }
}

/// Whether the only argument in a list is a lambda with a block.
fn only_gives_block(arguments: SyntaxNode<'_>) -> bool {
    let mut arguments = arguments.children();
    let first = arguments.next();
    arguments.next().is_none()
        && first.is_some_and(|only| only.kind() == SyntaxKind::LambdaExpr && has_block(only))
}

/// Whether `node` is the only argument of a call with a short name that starts a chain, such as
/// `not(a).b()`, where that chain is the condition of an `if`, a `while` or a `switch`. Such an argument
/// stays on the line of the call, and the tool then lets no lambda of it stay on the line of its `(`.
pub(super) fn is_kept_in_condition(node: SyntaxNode<'_>) -> bool {
    let list = node
        .parent()
        .filter(|list| list.kind() == SyntaxKind::Arguments && list.children().nth(1).is_none());
    let call = list.and_then(SyntaxNode::parent).filter(|call| {
        let name = call.first_token().text();
        call.kind() == SyntaxKind::CallExpr && name.chars().count() <= SHORT_NAME && !is_type(name)
    });
    // A comment between the name and its `(`, and an index right after the call, leave lambdas as
    // they are elsewhere.
    let chain = call
        .and_then(SyntaxNode::parent)
        .filter(|chain| {
            let next = chain.children().nth(1);
            next.is_none_or(|next| next.kind() != SyntaxKind::IndexStep)
        })
        .filter(|_| !list.is_some_and(|list| is_parted_by_a_line_comment(list.first_token())));
    let condition = chain.and_then(SyntaxNode::parent);
    condition.is_some_and(|condition| {
        matches!(
            condition.kind(),
            SyntaxKind::IfClause
                | SyntaxKind::WhileStmt
                | SyntaxKind::SwitchStmt
                | SyntaxKind::SwitchExpr
        )
    })
}

/// How the lines of a chain break.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    /// Nothing in it has a `.` before it.
    Plain,
    /// It has one call, the link with the index `call`, and as much as fits goes to a line up to that. The
    /// first `names` links are up to the name of a type and the one after it. The `.` after those
    /// starts a line when the last of theirs does. If there is more after the call, each `.` of that
    /// starts a line.
    Filled { call: usize, names: usize },
    /// Each `.` starts a line but for those of the names. The links up to one of the [`STAYING`]
    /// methods stay on the first line if they fit there.
    Broken(Names),
    /// The links are on a line of their own after the start, which as many go to as fit up to the call
    /// with the index `call`.
    Moved { call: usize },
    /// The links are on lines of their own after the start, where they break as in a chain that is
    /// [`Broken`](Self::Broken).
    MovedBroken,
}

/// The first links of a chain whose `.` does not start a line with the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Names {
    /// As many of these go to a line as fit.
    Filled(usize),
    /// These are on the first line.
    Joined(usize),
}

/// A start and the links after it.
struct Chain<'t> {
    root: Root<'t>,
    links: Vec<Link<'t>>,
    shape: Shape,
}

impl<'t> Chain<'t> {
    fn new(
        f: &Formatter<'t>,
        mut root: Root<'t>,
        mut links: Vec<Link<'t>>,
        is_condition: bool,
    ) -> Self {
        let shape = Shape::of(f, &root, &links);
        // Which lambda stays on the line of the last call, when that is no line of its own.
        let last = if is_condition {
            Hanging::None
        } else {
            Hanging::All
        };
        if is_condition || (links.is_empty() && !root.has_body) {
            root.hanging = last;
        }
        let names = shape.names(root.has_body);
        let staying = links.iter().rposition(Link::is_staying);
        // Those are on a line of their own already in a chain whose links are all after the first line.
        let staying = staying.filter(|_| shape != Shape::MovedBroken);
        let all = links.len();
        for (index, link) in links.iter_mut().enumerate() {
            link.hanging = if index >= names && staying.is_none_or(|staying| index > staying) {
                Hanging::All
            } else if index >= names
                && staying > Some(index)
                && (is_condition || link.gives_block())
                && !link.is_staying()
            {
                // The lines of the block break the links up to the one that they stay with.
                Hanging::All
            } else if is_condition || index + 1 == all {
                last
            } else {
                Hanging::Expressions
            };
        }
        Self { root, links, shape }
    }

    /// Whether the arguments of each link go with the line of its name, and not with the lines that the
    /// links start. They do when it ends in a call of one of the [`STAYING`] methods, or when none of
    /// its links has to start a line.
    fn has_own_lines(&self) -> bool {
        let all = self.links.len();
        self.links.last().is_some_and(Link::is_staying)
            || match self.shape {
                Shape::Filled { call, .. } => self.is_last(call),
                Shape::Broken(names) => {
                    matches!(names, Names::Filled(names) if names >= all)
                        || (self.root.has_body && all == 1)
                }
                _ => false,
            }
    }

    /// Starts the containers that the start of the chain is in. Gives the groups of the links that
    /// stay together, the outermost first.
    fn start(&self, f: &mut Formatter<'t>) -> Vec<GroupId> {
        let mut staying = Vec::new();
        match self.shape {
            Shape::Plain => {}
            Shape::Filled { call, .. } => {
                if !self.is_last(call) {
                    f.start_group();
                    f.start_indent(IndentKind::Continuation);
                }
            }
            Shape::Broken(_) => staying = self.start_broken(f),
            Shape::Moved { .. } | Shape::MovedBroken => {
                f.start_group();
                f.start_indent(IndentKind::Continuation);
            }
        }
        staying
    }

    /// Starts the containers of links that each start a line. Gives the groups of those that stay
    /// together, the outermost first.
    fn start_broken(&self, f: &mut Formatter<'t>) -> Vec<GroupId> {
        f.start_group();
        if !self.has_own_lines() {
            f.start_indent(IndentKind::Continuation);
        }
        let staying = self.links.iter().filter(|link| link.is_staying());
        staying.map(|_| f.start_group()).collect()
    }

    fn is_last(&self, link: usize) -> bool {
        link + 1 == self.links.len()
    }

    /// Whether it starts with a call with so short a name that its only argument stays on its line when
    /// the links break.
    fn keeps_argument(&self) -> bool {
        let Some(SyntaxElement::Node(call)) = self.root.element else {
            return false;
        };
        self.root.is_call()
            && matches!(self.shape, Shape::Broken(_))
            && !self.links.iter().any(Link::is_staying)
            && call.first_token().text().chars().count() <= SHORT_NAME
            && !is_type(call.first_token().text())
            && call.children().next().is_some_and(|list| {
                let mut arguments = list.children();
                let first = arguments.next();
                arguments.next().is_none()
                    && first.is_some_and(|only| only.kind() != SyntaxKind::LambdaExpr)
            })
    }

    /// Adds what the chain starts with. When that has indexes and the first `.` has to start a line if it
    /// has several, gives the group that is broken then.
    fn add_root(&self, f: &mut Formatter<'t>) -> Option<GroupId> {
        let ties = matches!(self.shape, Shape::Filled { .. })
            && !self.root.suffixes.is_empty()
            && !self.root.is_step();
        let lines = ties.then(|| f.start_group());
        match self.root.element {
            Some(SyntaxElement::Node(node)) if node.kind() == SyntaxKind::NewStep => {
                for part in children(node) {
                    match part {
                        SyntaxElement::Token(dot) => {
                            f.comments_joined(dot);
                            f.soft_line();
                            f.token(dot);
                        }
                        SyntaxElement::Node(created) => {
                            created_object(f, created, self.root.hanging);
                            f.end();
                            class_body(f, created);
                        }
                    }
                }
            }
            // Its name is a chain already, or it has none.
            Some(SyntaxElement::Node(node)) if node.kind() == SyntaxKind::ClassLiteralExpr => {
                children(node).for_each(|part| add(f, part));
            }
            Some(SyntaxElement::Node(node)) if self.keeps_argument() => {
                for part in children(node) {
                    match part {
                        SyntaxElement::Node(list) => children(list).for_each(|part| add(f, part)),
                        SyntaxElement::Token(token) => f.token(token),
                    }
                }
            }
            Some(SyntaxElement::Node(node))
                if matches!(node.kind(), SyntaxKind::NewExpr | SyntaxKind::CallExpr) =>
            {
                created_object(f, node, self.root.hanging);
                class_body(f, node);
            }
            Some(element) => add(f, element),
            None => {}
        }
        let has_no_indent = match self.shape {
            Shape::Plain => true,
            Shape::Filled { .. } | Shape::Broken(_) => self.has_own_lines(),
            _ => false,
        };
        if has_no_indent || self.root.has_body {
            indented_suffixes(f, &self.root.suffixes);
        } else {
            suffixes(f, &self.root.suffixes);
        }
        if ties {
            f.end();
        }
        lines
    }

    /// Adds the links, and ends what [`start`](Self::start) started, which gave `staying`. `start` is
    /// what [`add_root`](Self::add_root) gave.
    fn finish(&self, f: &mut Formatter<'t>, staying: &[GroupId], start: Option<GroupId>) {
        match self.shape {
            Shape::Plain => {}
            Shape::Filled { call, names } => {
                self.finish_filled(f, call, names, start);
            }
            Shape::Broken(names) => self.finish_broken(f, names, staying),
            Shape::Moved { .. } | Shape::MovedBroken => {
                let dot = self.links.first().and_then(|link| link.parts.first());
                if let Some(dot) = dot.map(|dot| first_token(*dot)) {
                    f.comments_joined(dot);
                    f.soft_line();
                    // One on a line of its own does not break the links.
                    f.comments_before(dot);
                }
                // The next time, a line break after the comment would leave the links more room.
                let is_joined = f.is_beside_comment();
                if let Shape::Moved { call } = self.shape {
                    f.start_group();
                    self.finish_moved(f, call, is_joined);
                    f.end();
                } else {
                    let staying = self.start_broken(f);
                    self.finish_broken(f, Names::Joined(usize::from(is_joined)), &staying);
                }
                f.end();
                f.end();
            }
        }
    }

    /// Adds the links of which each starts a line.
    fn finish_broken(&self, f: &mut Formatter<'t>, names: Names, staying: &[GroupId]) {
        let has_own_lines = self.has_own_lines();
        let mut groups = staying.iter().rev();
        // The group that the `.` of the next link breaks with.
        let mut group = groups.next();
        for (index, link) in self.links.iter().enumerate() {
            let is_joined = matches!(names, Names::Joined(joined) if index < joined);
            let is_attached = is_joined || (index == 0 && self.root.has_body);
            let add_name = |f: &mut Formatter<'t>| {
                if matches!(names, Names::Filled(filled) if index < filled) && !is_attached {
                    let (own, name) = link.add_apart(f, None);
                    return (Some(own), name);
                }
                if is_attached {
                    link.comments_joined(f);
                } else {
                    link.add_line(f);
                }
                // A `.` that starts no line has its arguments where a call without one has them.
                let own = if is_attached { None } else { group.copied() };
                (own, link.add_name(f))
            };
            let (own, name) = if has_own_lines {
                f.indent(IndentKind::Continuation, add_name)
            } else {
                add_name(f)
            };
            if link.is_staying() {
                f.end();
            }
            if has_own_lines {
                add_own_arguments(f, link, own, name);
            } else {
                link.add_rest(f, name);
            }
            if link.is_staying() {
                group = groups.next();
            }
        }
        if !has_own_lines {
            f.end();
        }
        f.end();
    }

    /// Adds the links that are on a line of their own, of which as many go to a line as fit up to the
    /// one with the index `call`. With `is_joined`, the first `.` starts no line.
    fn finish_moved(&self, f: &mut Formatter<'t>, call: usize, is_joined: bool) {
        f.start_group();
        let (mut group, mut name, mut tie) = (None, None, None);
        for (index, link) in self.links.iter().enumerate().take(call + 1) {
            if index < call {
                let is_joined = is_joined && index == 0;
                let add_whole = |f: &mut Formatter<'t>| link.add_whole(f, tie, is_joined);
                tie = Some(f.indent(IndentKind::Continuation, add_whole));
            } else if index == 0 {
                name = link.add_name(f);
            } else {
                let (own, of_name) = f.indent(IndentKind::Continuation, |f| link.add_apart(f, tie));
                (group, name) = (Some(own), of_name);
            }
        }
        f.end();
        let Some((last, rest)) = self.links.get(call..).and_then(<[_]>::split_first) else {
            return;
        };
        if rest.is_empty() {
            let add_rest = |f: &mut Formatter<'t>| {
                last.add_rest(f, name);
            };
            return match group {
                Some(group) => f.indent_if_broken(group, add_rest),
                None => add_rest(f),
            };
        }
        f.indent(IndentKind::Continuation, |f| {
            last.add_rest(f, name);
            for link in rest {
                link.add_line(f);
                let name = link.add_name(f);
                link.add_rest(f, name);
            }
        });
    }

    /// Adds the links of a chain with one call, of which the first `names` are those of a type.
    fn finish_filled(
        &self,
        f: &mut Formatter<'t>,
        call: usize,
        names: usize,
        start: Option<GroupId>,
    ) {
        let has_own_lines = self.has_own_lines();
        // The group that the next `.` starts a line with: one that is broken when what is before that `.`
        // has several lines.
        let mut tie = start;
        // The one around the name of a type.
        let mut all_names = None;
        let mut end = (None, None);
        for (index, link) in self.links.iter().enumerate().take(call + 1) {
            let is_attached = index == 0 && self.root.has_body;
            let is_name = index == call || index < names || is_attached;
            if index == 0 && (1..=call).contains(&names) {
                all_names = Some(f.start_group());
            }
            let add_link = |f: &mut Formatter<'t>| {
                if is_attached {
                    (None, link.add_name(f))
                } else if is_name {
                    let (own, name) = link.add_apart(f, tie);
                    (Some(own), name)
                } else {
                    (Some(link.add_whole(f, tie, false)), None)
                }
            };
            let (own, name) = if has_own_lines {
                f.indent(IndentKind::Continuation, add_link)
            } else {
                add_link(f)
            };
            if index == call {
                end = (own, name);
            } else if is_name {
                let add_rest = |f: &mut Formatter<'t>| {
                    if has_own_lines {
                        add_own_arguments(f, link, own, name);
                    } else {
                        link.add_rest(f, name);
                    }
                };
                tie = Some(f.group(add_rest).0);
                if index + 1 == names && all_names.is_some() {
                    f.end();
                    tie = all_names;
                }
            } else {
                tie = own;
            }
        }
        let Some((link, rest)) = self.links.get(call..).and_then(<[_]>::split_first) else {
            return;
        };
        let (own, name) = end;
        if has_own_lines {
            return add_own_arguments(f, link, own, name);
        }
        link.add_rest(f, name);
        for link in rest {
            link.add_line(f);
            let name = link.add_name(f);
            link.add_rest(f, name);
        }
        f.end();
        f.end();
    }
}

/// Adds the arguments of a link at a continuation from the line of its name, and its indexes at one
/// from the line that the chain starts on. `own` is the group of its `.`, if that can start a line.
fn add_own_arguments<'t>(
    f: &mut Formatter<'t>,
    link: &Link<'t>,
    own: Option<GroupId>,
    name: Option<GroupId>,
) {
    match own {
        Some(own) if link.arguments.is_some() => {
            f.indent_if_broken(own, |f| link.add_arguments(f, name));
        }
        _ => link.add_arguments(f, name),
    }
    indented_suffixes(f, &link.suffixes);
}

impl Shape {
    /// How many of the first links can be on the line of the start, but for those that stay together up
    /// to one of the [`STAYING`] methods.
    fn names(self, has_body: bool) -> usize {
        match self {
            Self::Filled { call, .. } => call + 1,
            Self::Broken(Names::Filled(names) | Names::Joined(names)) => {
                names.max(usize::from(has_body))
            }
            Self::Plain | Self::Moved { .. } | Self::MovedBroken => 0,
        }
    }

    fn of<'t>(f: &Formatter<'t>, root: &Root<'t>, links: &[Link<'t>]) -> Self {
        let Some(last) = links.len().checked_sub(1) else {
            return Self::Plain;
        };
        let first_call = links.iter().position(|link| link.arguments.is_some());
        // The names up to the first call, with its own.
        let names: Vec<_> = root
            .name()
            .into_iter()
            .chain(links.iter().map(Link::name))
            .take(first_call.unwrap_or(last).saturating_add(2))
            .collect();
        // How many links are up to the name of a type, and the one after it if no index is between them.
        let after_type = root.name().map_or(0, |_| filled(&names).saturating_sub(1));
        let of_type = match after_type.checked_sub(2).and_then(|link| links.get(link)) {
            Some(link) if !link.suffixes.is_empty() => after_type - 1,
            _ => after_type,
        };
        let staying = links.iter().rposition(Link::is_staying);
        if staying.is_none()
            && let Some(call) = only_call(root, links)
        {
            if root.can_fill() {
                return Self::Filled {
                    call,
                    names: of_type,
                };
            }
            if call > 0 || call == last {
                return Self::Moved { call };
            }
        }
        if !root.can_fill() {
            return match staying {
                Some(_) => Self::MovedBroken,
                None => Self::Broken(Names::Joined(0)),
            };
        }
        if of_type > 0 {
            return Self::Broken(Names::Filled(of_type));
        }
        // One whose only call is one of the staying methods is laid out like one with another start.
        if root.is_this() && (staying.is_none() || only_call(root, links).is_none()) {
            return Self::Broken(Names::Filled(1));
        }
        if staying.is_some() {
            return Self::Broken(Names::Joined(0));
        }
        let most = f.continuation() + 1;
        let of_root = width(
            f,
            root.element.into_iter(),
            root.suffixes.iter().copied(),
            most,
        );
        // One that is a name alone is counted with the names above.
        if root
            .element
            .is_some_and(|start| is_type(first_token(start).text()))
        {
            return Self::Broken(Names::Joined(0));
        }
        let widths = std::iter::once(of_root).chain(links.iter().map(|link| link.width(f, most)));
        let joined = joined(widths.map_while(|width| width), f.continuation());
        Self::Broken(Names::Joined(joined.min(links.len())))
    }
}

/// The index of the call of a chain that has one. One with an index after it is like a field.
fn only_call(root: &Root<'_>, links: &[Link<'_>]) -> Option<usize> {
    let mut calls = links.iter().enumerate().filter(|(_, link)| link.is_call());
    let (call, _) = calls.next()?;
    (calls.next().is_none() && !root.is_call()).then_some(call)
}

/// The width that parts of a chain have on one line, if that is at most `most`.
fn width<'t>(
    f: &Formatter<'t>,
    parts: impl Iterator<Item = SyntaxElement<'t>>,
    nodes: impl Iterator<Item = SyntaxNode<'t>>,
    most: usize,
) -> Option<usize> {
    let mut parts = parts.chain(nodes.map(SyntaxElement::Node));
    parts.try_fold(0, |sum, part| {
        let width = match part {
            SyntaxElement::Node(node) => flat_width(f, node, most)?,
            SyntaxElement::Token(token) => text_width(token.text()),
        };
        (sum + width <= most).then_some(sum + width)
    })
}

/// Adds the indexes and the operators after a part of a chain. A line breaks after a `[`.
fn suffixes<'t>(f: &mut Formatter<'t>, suffixes: &[SyntaxNode<'t>]) {
    for suffix in suffixes {
        f.comments_before(suffix.first_token());
        let mut parts = children(*suffix).peekable();
        f.group(|f| {
            while let Some(part) = parts.next_if(|part| part.kind() != SyntaxKind::RBracket) {
                add(f, part);
                if part.kind() == SyntaxKind::LBracket {
                    f.soft_line();
                }
            }
        });
        // Outside the group, so that a line comment before the `]` breaks nothing after the `[`.
        parts.for_each(|part| add(f, part));
    }
}

/// Adds them, with the lines of the indexes at a continuation.
fn indented_suffixes<'t>(f: &mut Formatter<'t>, all: &[SyntaxNode<'t>]) {
    // An indent takes in the line break after a line comment, so it is only there for an index.
    if all
        .first()
        .is_some_and(|first| first.kind() == SyntaxKind::IndexStep)
    {
        f.indent(IndentKind::Continuation, |f| suffixes(f, all));
    } else {
        suffixes(f, all);
    }
}

/// Adds the type arguments of a call, of which as many go to a line as fit.
fn filled_types<'t>(f: &mut Formatter<'t>, list: SyntaxNode<'t>) {
    f.comments_before(list.first_token());
    // The lines of a fill with a comment in it could be others the next time.
    let is_filled = !f.has_comments_before(list.last_token());
    let add_types = |f: &mut Formatter<'t>| {
        for part in children(list) {
            add(f, part);
            if part.kind() == SyntaxKind::Comma {
                f.line();
            }
        }
    };
    if is_filled {
        f.fill(add_types);
    } else {
        f.group(add_types);
    }
}
