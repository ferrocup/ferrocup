//! The plan for the imports of a file: which are left out, and in what order the others are.
//!
//! `docs/design/format-style.md` has the rules, and why they are safe, under "Sorting imports" and
//! "Removing unused imports". All of the plan is decided before the layout, from what the file with
//! its imports rewritten has as well, so that rewriting it again changes nothing.

use std::collections::{BTreeSet, HashSet};
use std::ops::Range;

use ferrocup_config::FormatterSettings;
use ferrocup_java_doc::{
    DocComment, DocNode, DocProblemKind, NodeKind, PieceKind, parse_traditional,
};
use ferrocup_java_lexer::{TokenKind, UnitValue, name_text, units};
use ferrocup_java_syntax::ast::{ImportDecl, Name, PackageDecl, TypedNode};
use ferrocup_java_syntax::{
    SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken, SyntaxTree, TokenId,
};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::TextRange;

use crate::doc_comments::has_changing_space;
use crate::doc_lines::DocLines;
use crate::regions::{Regions, is_marker};
use crate::removals::Removals;
use crate::tokens::{Role, can_document, is_comment, is_doc_block, role};

/// What the two rewrites of the imports do with a file.
#[derive(Debug, Default)]
pub(crate) struct Imports<'t> {
    /// The tokens of each import that is left out, in the order of the file.
    removed: Vec<Range<u32>>,
    section: Option<ImportSection<'t>>,
}

/// The imports of a file that stay, when they are put in order.
#[derive(Debug)]
pub(crate) struct ImportSection<'t> {
    /// The tokens from the first import, or a comment that goes with it, to the last. Those before the
    /// first of `imports` in the file stay before all of them.
    pub(crate) tokens: Range<u32>,
    /// Where the first import of the file that stays starts, with the comments that go with it.
    pub(crate) body: u32,
    /// The imports, in the order that they get.
    pub(crate) imports: Vec<PlacedImport<'t>>,
    /// Whether that is not the order of the file.
    pub(crate) is_reordered: bool,
}

/// An import that stays.
#[derive(Debug)]
pub(crate) struct PlacedImport<'t> {
    pub(crate) node: SyntaxNode<'t>,
    pub(crate) group: ImportGroup,
    /// Its tokens and those of the comments that go with it. Imports that are left out can be among
    /// them, after it.
    pub(crate) tokens: Range<u32>,
    /// The end of the import and of the comments on its line. The tokens from there on are the
    /// comments of the imports that are left out after it.
    pub(crate) line_end: u32,
}

/// Whether a comment is among some tokens.
fn has_comment(tree: &SyntaxTree, mut tokens: Range<u32>) -> bool {
    tokens.any(|index| {
        let token = tree.token(TokenId::new(index));
        token.is_some_and(|token| is_comment(token.kind()))
    })
}

impl PlacedImport<'_> {
    /// Whether a comment that goes with the import is before it.
    pub(crate) fn has_comment_before(&self) -> bool {
        let before = self.tokens.start..self.node.first_token().id().get();
        has_comment(self.node.tree(), before)
    }
}

/// The groups of the imports, in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum ImportGroup {
    Static,
    Module,
    Other,
}

/// What an import says.
#[derive(Debug)]
struct Import<'t> {
    node: SyntaxNode<'t>,
    group: ImportGroup,
    /// The name, up to a `.*`.
    name: String,
    is_wildcard: bool,
}

impl<'t> Import<'t> {
    fn of(import: ImportDecl<'t>) -> Self {
        let group = if import.static_kw().is_some() {
            ImportGroup::Static
        } else if import.module_kw().is_some() {
            ImportGroup::Module
        } else {
            ImportGroup::Other
        };
        Self {
            node: import.syntax(),
            group,
            name: import.name().map_or_default(full_name),
            is_wildcard: import.star().is_some(),
        }
    }

    fn tokens(&self) -> Range<u32> {
        tokens_of(self.node)
    }

    /// The text that the imports of a group are in the order of.
    fn sorted_by(&self) -> String {
        let end = if self.is_wildcard { ".*" } else { "" };
        format!("{}{end}", self.name)
    }

    /// The name that the import gives a meaning to, when it is of a single type or member.
    fn single_name(&self) -> Option<&str> {
        let is_single = !self.is_wildcard && self.group != ImportGroup::Module;
        is_single.then(|| self.name.rsplit('.').next()).flatten()
    }

    /// Whether the import is of the file's own package, or of all of `java.lang`, which each file
    /// has without it (JLS 7.3, 7.5.2).
    fn adds_nothing(&self, package: Option<&str>) -> bool {
        self.group == ImportGroup::Other
            && if self.is_wildcard {
                self.name == "java.lang" || package == Some(self.name.as_str())
            } else {
                let qualifier = self.name.rsplit_once('.').map(|(qualifier, _)| qualifier);
                qualifier.is_some() && qualifier == package
            }
    }
}

impl<'t> Imports<'t> {
    /// Plans what to do with the imports of a file. `removals` has the semicolons that are left out.
    pub(crate) fn plan(
        tree: &'t SyntaxTree,
        settings: &FormatterSettings,
        (regions, removals): (&Regions, &Removals),
        doc_lines: &DocLines,
    ) -> Self {
        if !settings.sort_imports && !settings.remove_unused_imports {
            return Self::default();
        }
        let file = tree.root();
        let imports: Vec<Import<'t>> = file
            .children()
            .filter_map(ImportDecl::cast)
            .map(Import::of)
            .collect();
        let (Some(first), Some(last)) = (imports.first(), imports.last()) else {
            return Self::default();
        };
        let start = section_start(tree, (removals, doc_lines), first.tokens().start);
        let end = after_comments_on_line(tree, (removals, doc_lines), last.tokens().end);
        if !can_change(tree, settings, (regions, removals), start..end) {
            return Self::default();
        }
        let members = (tree.version().number() == 8).then(|| MemberImports::of(file));
        let (removed, stay) = if settings.remove_unused_imports {
            let Some(parted) = split_removed(tree, imports, (removals, start), members.as_ref())
            else {
                return Self::default();
            };
            parted
        } else {
            (Vec::new(), imports)
        };
        if stay.is_empty() && first_semicolon_moves_documentation(tree, removals) {
            return Self::default();
        }
        let is_sorted = settings.sort_imports
            && members
                .as_ref()
                .is_none_or(|members| can_sort_at_8(members, &stay));
        let section = is_sorted
            .then(|| ImportSection::sorted(tree, (removals, doc_lines), (stay, &removed), start))
            .flatten();
        if section
            .as_ref()
            .is_some_and(|section| section.gives_documentation(tree, (removals, doc_lines), end))
        {
            return Self::default();
        }
        Self {
            removed: removed.iter().map(Import::tokens).collect(),
            section,
        }
    }

    /// The tokens of each import that is left out, in the order of the file.
    pub(crate) fn removed(&self) -> &[Range<u32>] {
        &self.removed
    }

    /// The imports that stay, when they are put in order. It is given once.
    pub(crate) fn take_section(&mut self) -> Option<ImportSection<'t>> {
        self.section.take()
    }
}

impl<'t> ImportSection<'t> {
    /// Puts some imports of a file in order. `start` is where the comments that go with the first of
    /// the file start.
    ///
    /// The comments of an import that is left out, on its line or above it, go with the import before
    /// it that stays, and stay before all of them when there is none, as google-java-format 2.0.0 has
    /// them. Where a documentation comment is among them, they go with the import after them, since one
    /// that moves to the end of the imports could come to document what follows them.
    fn sorted(
        tree: &SyntaxTree,
        (removals, doc_lines): (&Removals, &DocLines),
        (imports, removed): (Vec<Import<'t>>, &[Import<'t>]),
        start: u32,
    ) -> Option<Self> {
        let after = |index| after_comments_on_line(tree, (removals, doc_lines), index);
        let is_documentation = |index| {
            let token = tree.token(TokenId::new(index));
            token.is_some_and(|token| {
                token.kind() == SyntaxKind::DocComment || doc_lines.documents(token)
            })
        };
        let mut removed = removed.iter().map(Import::tokens).peekable();
        // The end of what the imports left out before `limit` leave behind, from `from` on, when
        // that goes with what is before it.
        let mut past_removed = |from: u32, limit: u32| {
            let mut last = None;
            while let Some(left_out) = removed.next_if(|left_out| left_out.start < limit) {
                last = Some(left_out.end);
            }
            last.map(after)
                .filter(|&end| has_comment(tree, from..end) && !(from..end).any(is_documentation))
        };
        let first = imports.first().map(|import| import.tokens().start);
        let body = first.and_then(|first| past_removed(start, first));
        let body = body.unwrap_or(start);
        let mut end = body;
        let mut imports = imports.into_iter().peekable();
        let mut placed: Vec<(String, PlacedImport<'t>)> = Vec::new();
        while let Some(import) = imports.next() {
            let before = end;
            let next = imports.peek().map(|next| next.tokens().start);
            let line_end = after(import.tokens().end);
            end = past_removed(line_end, next.unwrap_or(u32::MAX)).unwrap_or(line_end);
            let placed_import = PlacedImport {
                node: import.node,
                group: import.group,
                tokens: before..end,
                line_end,
            };
            placed.push((import.sorted_by(), placed_import));
        }
        let is_before = |(name, one): &(String, PlacedImport<'t>),
                         (other_name, other): &(String, PlacedImport<'t>)| {
            (one.group, name) <= (other.group, other_name)
        };
        let is_reordered = !placed.is_sorted_by(is_before);
        placed.sort_by(|(name, one), (other_name, other)| {
            (one.group, name).cmp(&(other.group, other_name))
        });
        (!placed.is_empty()).then(|| Self {
            tokens: start..end,
            body,
            imports: placed.into_iter().map(|(_, import)| import).collect(),
            is_reordered,
        })
    }

    /// Whether a `///` comment after an import on its line comes to be after the last import, where it
    /// would document the declaration after the imports, which start before `end`. It would not when that
    /// has a comment of its own, because an empty line is between the two.
    fn gives_documentation(
        &self,
        tree: &SyntaxTree,
        (removals, doc_lines): (&Removals, &DocLines),
        end: u32,
    ) -> bool {
        let is_moved = self.is_reordered
            && self.imports.last().is_some_and(|last| {
                has_documentation(tree, tokens_of(last.node).end..last.tokens.end)
            });
        let is_documented = || {
            let after =
                (end..tree.token_count()).map_while(|index| tree.token(TokenId::new(index)));
            after
                .take_while(|token| token.is_skipped() || removals.has(tree, token.id().get()))
                .any(|token| token.kind() == SyntaxKind::DocComment || doc_lines.documents(token))
        };
        is_moved
            && match first_code_from(tree, removals, end) {
                Some(SyntaxKind::Eof) => false,
                Some(SyntaxKind::Semi) => true,
                _ => !is_documented(),
            }
    }
}

/// Whether the imports, which have these tokens with their comments, can be rewritten at all.
///
/// They are left as written when a region with formatting turned off, or a marker of one, is among
/// them. They are as well when a `;` that is a declaration of its own stays among them, or whitespace
/// that is written as a Unicode escape is there or right before or after them, because each is kept and
/// goes with no import. What is after the imports would come to stand beside one before them. So are they
/// when a `///` is between the last one and a `;` that stays, which stays only because of that comment.
fn can_change(
    tree: &SyntaxTree,
    settings: &FormatterSettings,
    (regions, removals): (&Regions, &Removals),
    section: Range<u32>,
) -> bool {
    let mut tokens = section
        .clone()
        .filter_map(|index| tree.token(TokenId::new(index)));
    let is_declaration = |token: SyntaxToken<'_>| {
        token.kind() == SyntaxKind::Semi
            && token.parent().kind() == SyntaxKind::CompilationUnit
            && !removals.has(tree, token.id().get())
    };
    if tokens.any(|token| is_marker(token, settings) || is_declaration(token)) {
        return false;
    }
    if regions.touch(&section) {
        return false;
    }
    let is_line =
        |token: SyntaxToken<'_>| token.kind() == SyntaxKind::DocLineComment && can_document(token);
    let holds_semicolon = first_code_from(tree, removals, section.end) == Some(SyntaxKind::Semi)
        && (first_after_code(tree, removals, section.end)..section.end)
            .any(|index| tree.token(TokenId::new(index)).is_some_and(is_line));
    if holds_semicolon {
        return false;
    }
    let is_space = |index: &u32| role(tree, *index) != Role::Text;
    let before = (0..section.start).rev().take_while(is_space);
    let after = (section.end..tree.token_count()).take_while(is_space);
    !before
        .chain(section)
        .chain(after)
        .any(|index| role(tree, index) == Role::Escaped)
}

/// Whether the javac of Java 8 reads the imports the same once they are in order.
///
/// Each import that [`MemberImports`] has keeps the same imports before it. Nothing is moved at all
/// when a static import is of a type that the file declares, or of a member of one.
fn can_sort_at_8(members: &MemberImports, imports: &[Import<'_>]) -> bool {
    let is_static = |import: &Import<'_>| import.group == ImportGroup::Static;
    if imports
        .iter()
        .any(|import| is_static(import) && members.is_of_own(import))
    {
        return false;
    }
    let mut sorted: Vec<(usize, &Import<'_>)> = imports.iter().enumerate().collect();
    sorted.sort_by_cached_key(|(_, import)| (import.group, import.sorted_by()));
    // One more than the highest place in the file of the imports so far.
    let mut reached = 0;
    sorted
        .into_iter()
        .enumerate()
        .all(|(place, (written, import))| {
            let has_same_before = written == place && reached <= place;
            reached = reached.max(written.saturating_add(1));
            has_same_before || !members.has(import)
        })
}

/// The imports for which the javac of Java 8 may read the members of a type.
///
/// It does so as soon as it reads the import, and then reads what the type extends too. When that
/// leads back to the file, only the imports before that one are known there, and nothing that a type of
/// the file inherits is. So another import that comes before it, or no longer does, can change what a
/// name means. The same is so when the import itself is gone.
#[derive(Debug)]
struct MemberImports {
    /// The types that the file declares, by their full names.
    own: HashSet<String>,
}

impl MemberImports {
    fn of(file: SyntaxNode<'_>) -> Self {
        let package = package_name(file);
        let names = file.children().filter_map(declared_type);
        let own = names.map(|name| match &package {
            Some(package) => format!("{package}.{name}"),
            None => name,
        });
        Self { own: own.collect() }
    }

    fn has(&self, import: &Import<'_>) -> bool {
        self.is_of_own(import) || may_read_members(import)
    }

    /// Whether an import is of a type that the file declares, or of a member of one.
    fn is_of_own(&self, import: &Import<'_>) -> bool {
        let name = import.name.as_str();
        let starts = name
            .match_indices('.')
            .filter_map(|(dot, _)| name.get(..dot));
        starts.chain([name]).any(|start| self.own.contains(start))
    }
}

/// Whether an import may be of a member of a type: a static one, or one with a word before the last
/// `.` that does not start as the name of a package does.
///
/// Whether a word names a type is written in another file. So this goes by how names are written,
/// and takes a type whose name starts with a lowercase letter for a package.
fn may_read_members(import: &Import<'_>) -> bool {
    let qualifier = if import.is_wildcard {
        Some(import.name.as_str())
    } else {
        import.name.rsplit_once('.').map(|(qualifier, _)| qualifier)
    };
    import.group == ImportGroup::Static
        || qualifier.is_some_and(|qualifier| {
            let mut words = qualifier.split('.');
            words.any(|word| !word.starts_with(|first: char| first.is_ascii_lowercase()))
        })
}

/// The name of a type that a file declares.
fn declared_type(declaration: SyntaxNode<'_>) -> Option<String> {
    let is_type = matches!(
        declaration.kind(),
        SyntaxKind::ClassDecl
            | SyntaxKind::InterfaceDecl
            | SyntaxKind::EnumDecl
            | SyntaxKind::RecordDecl
            | SyntaxKind::AnnotationInterfaceDecl
    );
    let name = declaration
        .children_with_tokens()
        .filter_map(SyntaxElement::token)
        .find(|token| token.lexer_kind() == TokenKind::Identifier && is_declared(*token));
    name.filter(|_| is_type).map(text_of_name)
}

/// Parts the imports of a file into those that are left out and those that stay.
///
/// It is `None` when a documentation comment would come to document what is after the imports, because
/// no import that stays is after the comment any more. All imports are then left as written. `start`
/// is where the comments that go with the first import start. At Java 8, `members` says which imports
/// stay, though nothing uses them.
fn split_removed<'t>(
    tree: &'t SyntaxTree,
    imports: Vec<Import<'t>>,
    (removals, start): (&Removals, u32),
    members: Option<&MemberImports>,
) -> Option<(Vec<Import<'t>>, Vec<Import<'t>>)> {
    let package = package_name(tree.root());
    let mut uses = None;
    let mut seen = HashSet::new();
    let adds_nothing: Vec<bool> = imports
        .iter()
        .map(|import| {
            !seen.insert((import.group, import.sorted_by()))
                || import.adds_nothing(package.as_deref())
        })
        .collect();
    let end = imports.last().map_or(start, |import| import.tokens().end);
    // The names that the uses in the file are looked through for.
    let single: Vec<String> = imports
        .iter()
        .filter_map(|import| import.single_name().map(str::to_owned))
        .collect();
    // The end of the last import that stays.
    let mut after_last = None;
    let (mut removed, mut stay) = (Vec::new(), Vec::new());
    for (import, adds_nothing) in imports.into_iter().zip(adds_nothing).rev() {
        let mut is_unused = || {
            import.single_name().is_some_and(|name| {
                let uses: &Uses = uses.get_or_insert_with(|| used_names(tree, &single));
                !uses.names.contains(name) && !uses.has_full_name(&import.name)
            })
        };
        let is_needed = members.is_some_and(|members| members.has(&import));
        if adds_nothing || (!is_needed && is_unused()) {
            removed.push(import);
        } else {
            after_last = after_last.or(Some(import.tokens().end));
            stay.push(import);
        }
    }
    removed.reverse();
    stay.reverse();
    let after_last = after_last.unwrap_or_else(|| first_after_code(tree, removals, start));
    (!has_documentation(tree, after_last..end)).then_some((removed, stay))
}

/// Whether the first declaration of a file with no package would have other documentation once all of
/// the imports are gone, because a `;` is the first token then.
///
/// The JDK takes the comment before the declaration while an import is there. From JDK 21, in a file with
/// neither an import nor a package, it takes the one before the first token, also when that is a `;`. A
/// file of an older version may be read by such a JDK, so the version does not count. No `;` is before a
/// package.
fn first_semicolon_moves_documentation(tree: &SyntaxTree, removals: &Removals) -> bool {
    let file = tree.root();
    let mut declarations = file.children();
    let declaration = declarations.find(|child| child.kind() != SyntaxKind::ImportDecl);
    let Some(declaration) = declaration.map(SyntaxNode::first_token) else {
        return false;
    };
    let mut semicolons = file.children_with_tokens().filter_map(SyntaxElement::token);
    let first = semicolons
        .find(|token| token.kind() == SyntaxKind::Semi && !removals.has(tree, token.id().get()));
    let Some(first) = first.filter(|first| first.id() < declaration.id()) else {
        return false;
    };
    // The comments of the imports stay before the `;`.
    has_documentation(tree, 0..first.id().get())
        || std::iter::successors(declaration.previous(), |token| token.previous())
            .take_while(|token| token.is_skipped())
            .any(can_document)
}

/// Whether a comment that would document a declaration right after it is among some tokens.
fn has_documentation(tree: &SyntaxTree, mut tokens: Range<u32>) -> bool {
    tokens.any(|index| {
        let token = tree.token(TokenId::new(index));
        token.is_some_and(can_document)
    })
}

/// The names that a file may look up in its imports.
#[derive(Debug, Default)]
struct Uses {
    names: HashSet<String>,
    /// Each name with a `.` in it that a reference of a documentation comment has, at Java 8. The starts
    /// of a name are not here, because together they are as long as the square of it.
    full_names: BTreeSet<String>,
}

impl Uses {
    /// Whether a reference has a full name, alone or as the start of a longer one.
    fn has_full_name(&self, name: &str) -> bool {
        let start = format!("{name}.");
        // The first name that is not before `start` has it, if any does.
        let mut longer = self.full_names.range(start.clone()..);
        self.full_names.contains(name) || longer.next().is_some_and(|next| next.starts_with(&start))
    }
}

/// The names that a file may look up in its imports: each identifier outside them that
/// [`is_looked_up`], and those of the documentation comments, of which some are full names.
///
/// Only the names in `wanted` have to be answered for. A comment is read when the code lacks one of
/// them, and the comment can have it.
fn used_names(tree: &SyntaxTree, wanted: &[String]) -> Uses {
    let mut uses = Uses::default();
    let mut imports = tree
        .root()
        .children()
        .filter(|child| child.kind() == SyntaxKind::ImportDecl)
        .map(tokens_of)
        .peekable();
    let mut comments = Vec::new();
    for token in tree.tokens() {
        let index = token.id().get();
        while imports.next_if(|import| import.end <= index).is_some() {}
        let is_in_import = imports.peek().is_some_and(|import| import.contains(&index));
        match token.kind() {
            SyntaxKind::DocComment => comments.push(token),
            // Nothing reads the references of a Markdown comment yet, so any word of it counts.
            // Before Java 23 it is no documentation, and no word of it counts.
            SyntaxKind::DocLineComment if can_document(token) => comments.push(token),
            _ if !is_in_import && is_name(token) && is_looked_up(token) => {
                uses.names.insert(text_of_name(token));
            }
            _ => {}
        }
    }
    let missing: Vec<&str> = wanted
        .iter()
        .map(String::as_str)
        .filter(|name| !uses.names.contains(*name))
        .collect();
    if missing.is_empty() {
        return uses;
    }
    for comment in comments {
        if !can_name(comment, &missing) {
            continue;
        }
        if comment.kind() == SyntaxKind::DocComment {
            add_references(comment, &mut uses);
        } else {
            add_words(comment, comment.range(), &mut uses.names);
        }
    }
    uses
}

/// The most names that a comment is searched for, one after another, before it is read. For more,
/// reading it costs less.
const MOST_SEARCHED: usize = 8;

/// Whether reading a documentation comment can give one of some names. The words of a comment that
/// is ASCII and has no backslash are parts of it as it is written. At Java 8 a full name is put
/// together from several.
fn can_name(comment: SyntaxToken<'_>, names: &[&str]) -> bool {
    let text = comment.text();
    comment.tree().version() < JavaVersion::JAVA_9
        || names.len() > MOST_SEARCHED
        || !text.is_ascii()
        || text.contains('\\')
        || names.iter().any(|name| text.contains(name))
}

/// Adds the names that the references of a traditional documentation comment look up.
///
/// Any word counts where the comment, or a tag in it, is not understood, which only keeps an import.
fn add_references(comment: SyntaxToken<'_>, uses: &mut Uses) {
    let tree = comment.tree();
    let read = parse_traditional(tree.text(), comment.range(), tree.version());
    let is_understood = |comment: &DocComment| {
        let mut problems = comment.problems().iter();
        // One `<` or `&` is text, and what is after it is read as ever.
        problems.all(|problem| {
            matches!(
                problem.kind,
                DocProblemKind::MalformedHtml | DocProblemKind::MalformedEntity
            )
        })
    };
    let read = read.ok().filter(is_understood);
    let Some(read) = read.filter(|read| !is_read_in_another_way(comment, read)) else {
        return add_words(comment, comment.range(), &mut uses.names);
    };
    for node in read.nodes() {
        match node.kind() {
            NodeKind::Reference => add_looked_up(comment, node.range(), uses),
            NodeKind::BlockTag | NodeKind::InlineTag if !is_known_tag(node, comment) => {
                add_words(comment, node.range(), &mut uses.names);
            }
            _ => {}
        }
    }
}

/// Whether a newer documentation tool reads all of a comment in another way than the JDK of the file's
/// version. A doctype, a CDATA section or an element that has an attribute with a `-` in its name can
/// hide what comes after it, or show it. So can unusual white space, once the comment is moved.
///
/// The element itself is not looked for, only the marks of such an attribute in any order. A layout can
/// add a `<p>` before them, and sort the tags that they are in.
fn is_read_in_another_way(comment: SyntaxToken<'_>, read: &DocComment) -> bool {
    let version = comment.tree().version();
    let text = characters(comment, comment.range()).to_ascii_lowercase();
    has_changing_space(&text)
        || version < JavaVersion::JAVA_20 && text.contains("<![cdata[")
        || version < JavaVersion::JAVA_10 && text.contains("<!doctype")
        || version < JavaVersion::JAVA_9
            && !read.problems().is_empty()
            && text.contains('-')
            && text.contains('=')
}

/// Whether a tag names types with nothing but the references in it, also to a documentation tool that
/// is newer than the file's version, as one that builds the documentation of an older release is.
///
/// A `{@snippet}` can name one in a comment of its code, and an `{@inheritDoc}` takes a type only from
/// Java 22 on. The version may not know a tag, or a tag in the text of another one, and then has no
/// reference for what is in it.
fn is_known_tag(tag: DocNode<'_>, comment: SyntaxToken<'_>) -> bool {
    let mut pieces = tag.pieces();
    let name = pieces.find(|piece| piece.kind() == PieceKind::Name);
    let name = name.map_or("", |name| name.text());
    let version = comment.tree().version();
    let has_tag_in_it = || characters(comment, tag.range()).matches("{@").count() > 1;
    if tag.kind() == NodeKind::InlineTag && version < JavaVersion::JAVA_17 && has_tag_in_it() {
        return matches!(name, "code" | "literal");
    }
    match name {
        "author" | "code" | "deprecated" | "docRoot" | "exception" | "hidden" | "link"
        | "linkplain" | "literal" | "param" | "see" | "serial" | "serialData" | "serialField"
        | "since" | "throws" | "value" | "version" => true,
        "index" | "provides" | "uses" => version >= JavaVersion::JAVA_9,
        "summary" => version >= JavaVersion::JAVA_10,
        "systemProperty" => version >= JavaVersion::JAVA_12,
        "return" => tag.kind() == NodeKind::BlockTag || version >= JavaVersion::JAVA_16,
        // Until then, what looks like one in a value or after a name can be text to a newer JDK.
        "spec" => version >= JavaVersion::JAVA_24,
        _ => false,
    }
}

/// Adds the words of a reference, but for those after a `.` or a `#`, which are found in what is
/// before them. The first of the type is looked up, and so is that of each parameter's type.
fn add_looked_up(comment: SyntaxToken<'_>, range: TextRange, uses: &mut Uses) {
    let text = characters(comment, range);
    let mut start = 0;
    for (at, sign) in text.match_indices(['.', '#', ',', '(', ')', '/']) {
        add_words_of(
            comment,
            text.get(start..at).unwrap_or_default(),
            &mut uses.names,
        );
        start = at + sign.len();
        if matches!(sign, "." | "#") {
            let rest = text.get(start..).unwrap_or_default();
            let is_part = |character: char| !character.is_ascii() || is_plain(character);
            start += rest.len() - rest.trim_start_matches(is_part).len();
        }
    }
    add_words_of(
        comment,
        text.get(start..).unwrap_or_default(),
        &mut uses.names,
    );
    if comment.tree().version() < JavaVersion::JAVA_9 {
        add_full_names(comment, &text, &mut uses.full_names);
    }
}

/// Adds each name with a `.` in it of a reference. A `#` counts as a `.`, as in the name of a static
/// import. The documentation tool of JDK 8 finds a type by its full name only where the file has an
/// import of it.
fn add_full_names(comment: SyntaxToken<'_>, reference: &str, names: &mut BTreeSet<String>) {
    let is_end = |character: char| character.is_ascii() && !is_plain(character) && character != '.';
    for name in reference.replace('#', ".").split(is_end) {
        let mut full = String::new();
        let mut has_dot = false;
        for word in name.split('.') {
            let word = name_text(word, comment.tree().version());
            if full.is_empty() {
                full.push_str(&word);
            } else {
                full.push('.');
                full.push_str(&word);
                has_dot = true;
            }
        }
        if has_dot {
            names.insert(full);
        }
    }
}

/// A character of ASCII that can be in a name.
fn is_plain(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '$')
}

/// The characters of a part of a comment, with its Unicode escapes translated.
fn characters(comment: SyntaxToken<'_>, range: TextRange) -> String {
    let units = units(comment.tree().text(), range).into_iter().flatten();
    let characters = units.map(|unit| match unit.value {
        UnitValue::Character(character) => character,
        UnitValue::Surrogate(_) => ' ',
    });
    characters.collect()
}

/// Adds each word of a part of a comment.
fn add_words(comment: SyntaxToken<'_>, range: TextRange, names: &mut HashSet<String>) {
    add_words_of(comment, &characters(comment, range), names);
}

/// Adds each word of some text of a comment. A character that can be ignored in a name, or a backslash of
/// Markdown, ends a word and does not, both.
fn add_words_of(comment: SyntaxToken<'_>, text: &str, names: &mut HashSet<String>) {
    let is_part = |character: char| is_plain(character) || character.is_alphanumeric();
    let is_doubtful =
        |character: char| character == '\\' || (!character.is_ascii() && !is_part(character));
    let joined: String = text.chars().filter(|&each| !is_doubtful(each)).collect();
    // A letter of a name outside ASCII can be none of a word here, such as a currency sign.
    let whole = text.split(|character: char| character.is_ascii() && !is_plain(character));
    let words = text.split(|character| !is_part(character));
    let joined = joined.split(|character| !is_part(character));
    let version = comment.tree().version();
    names.extend(
        whole
            .clone()
            .map(|word| name_text(word, version).into_owned()),
    );
    names.extend(whole.chain(words).chain(joined).map(str::to_owned));
}

/// Whether a token is a word that can be a name.
fn is_name(token: SyntaxToken<'_>) -> bool {
    matches!(
        token.kind(),
        SyntaxKind::Identifier | SyntaxKind::Underscore
    )
}

/// Whether a name can be found in an import. One that is declared, a label, and a name after a `.` or
/// a `::` are found elsewhere (JLS 6.5.2, 14.7, 15.13).
fn is_looked_up(name: SyntaxToken<'_>) -> bool {
    !is_declared(name) && !is_selected(name)
}

/// Whether a name is the one that a declaration gives, or a label.
fn is_declared(name: SyntaxToken<'_>) -> bool {
    use SyntaxKind as Kind;
    matches!(
        name.parent().kind(),
        Kind::ClassDecl
            | Kind::InterfaceDecl
            | Kind::EnumDecl
            | Kind::RecordDecl
            | Kind::AnnotationInterfaceDecl
            | Kind::TypeParameter
            | Kind::VariableDeclarator
            | Kind::MethodDecl
            | Kind::ConstructorDecl
            | Kind::CompactConstructorDecl
            | Kind::Parameter
            | Kind::EnumConstant
            | Kind::RecordComponent
            | Kind::TypePattern
            | Kind::CatchParameter
            | Kind::InferredParameter
            | Kind::LabeledStmt
            | Kind::BreakStmt
            | Kind::ContinueStmt
    )
}

/// Whether a name is after a `.` or a `::`, with nothing between but type arguments.
fn is_selected(name: SyntaxToken<'_>) -> bool {
    let is_sign =
        |token: SyntaxToken<'_>| matches!(token.kind(), SyntaxKind::Dot | SyntaxKind::ColonColon);
    let Some(before) = previous_code(name) else {
        return false;
    };
    let arguments = Some(before.parent())
        .filter(|node| node.kind() == SyntaxKind::TypeArguments && node.last_token() == before);
    is_sign(before)
        || arguments
            .and_then(|arguments| previous_code(arguments.first_token()))
            .is_some_and(is_sign)
}

/// The token before another that the grammar reads.
fn previous_code(token: SyntaxToken<'_>) -> Option<SyntaxToken<'_>> {
    std::iter::successors(token.previous(), |token| token.previous())
        .find(|token| !token.is_skipped())
}

/// The name of the package that a file declares.
fn package_name(file: SyntaxNode<'_>) -> Option<String> {
    let package = file.children().find_map(PackageDecl::cast)?;
    package.name().map(full_name)
}

/// A name with its dots, as names are compared.
fn full_name(name: Name<'_>) -> String {
    let parts: Vec<String> = name.parts().map(text_of_name).collect();
    parts.join(".")
}

/// The text of a word of a name, as names are compared.
fn text_of_name(name: SyntaxToken<'_>) -> String {
    name_text(name.text(), name.tree().version()).into_owned()
}

/// The indexes of the tokens of a node.
fn tokens_of(node: SyntaxNode<'_>) -> Range<u32> {
    node.first_token().id().get()..node.last_token().id().get().saturating_add(1)
}

/// The first token of those that go with the first import, which starts at `import`: the comments
/// before it, up to an empty line, to an escape of whitespace or to what is on the line of the code
/// before.
///
/// A `/** */` goes with none, because the layout takes the empty line after it out, and
/// then nothing says that it is one at the head of the file.
fn section_start(
    tree: &SyntaxTree,
    (removals, doc_lines): (&Removals, &DocLines),
    import: u32,
) -> u32 {
    let floor = match first_after_code(tree, removals, import) {
        0 => 0,
        // One that starts with a further `*`, or with `///`, is on the line of the code too.
        code => comments_on_line(tree, removals, code, |token| {
            is_doc_block(token.kind(), token.text())
        }),
    };
    let mut start = import;
    let mut breaks = 0;
    for index in (floor..import).rev() {
        if role(tree, index) == Role::Escaped {
            break;
        }
        if removals.has(tree, index) && role(tree, index) == Role::Text {
            // The line breaks on its two sides do not add up.
            breaks = 0;
            continue;
        }
        let token = tree.token(TokenId::new(index));
        match token.map(SyntaxToken::kind) {
            Some(SyntaxKind::LineTerminator) => breaks += 1,
            Some(SyntaxKind::DocComment) => break,
            _ if token.is_some_and(|token| doc_lines.documents(token)) => break,
            Some(kind) if is_comment(kind) => {
                start = index;
                breaks = 0;
            }
            _ => {}
        }
        if breaks > 1 {
            break;
        }
    }
    start
}

/// The kind of the first token from `index` on that the grammar reads and that is not left out.
pub(crate) fn first_code_from(
    tree: &SyntaxTree,
    removals: &Removals,
    index: u32,
) -> Option<SyntaxKind> {
    (index..tree.token_count()).find_map(|index| {
        let token = tree.token(TokenId::new(index));
        let token = token.filter(|token| !token.is_skipped() && !removals.has(tree, index))?;
        Some(token.kind())
    })
}

/// The index after the last token before `index` that the grammar reads and that is not left out.
fn first_after_code(tree: &SyntaxTree, removals: &Removals, index: u32) -> u32 {
    let mut before = (0..index).rev();
    before
        .find(|&index| {
            let token = tree.token(TokenId::new(index));
            token.is_some_and(|token| !token.is_skipped()) && !removals.has(tree, index)
        })
        .map_or(0, |code| code.saturating_add(1))
}

/// The index after the comments that go with the import that ends before `index`, on its line.
///
/// A `/** */` is none of them, because it may document what follows, and neither is a `///` that does.
fn after_comments_on_line(
    tree: &SyntaxTree,
    (removals, doc_lines): (&Removals, &DocLines),
    index: u32,
) -> u32 {
    comments_on_line(tree, removals, index, |token| {
        token.kind() == SyntaxKind::DocComment || doc_lines.documents(token)
    })
}

/// The index after the comments that follow the token before `index` on its line, up to one that
/// `ends` them. It is `index` when there is none.
pub(crate) fn comments_on_line(
    tree: &SyntaxTree,
    removals: &Removals,
    index: u32,
    ends: impl Fn(SyntaxToken<'_>) -> bool,
) -> u32 {
    let mut end = index;
    for index in index..tree.token_count() {
        let Some(token) = tree.token(TokenId::new(index)) else {
            break;
        };
        match token.kind() {
            SyntaxKind::Whitespace => {}
            // One that is an escape ends no line of the file.
            SyntaxKind::LineTerminator if role(tree, index) == Role::Escaped => {}
            kind if is_comment(kind) && !ends(token) => end = index.saturating_add(1),
            _ if removals.has(tree, index) => {}
            _ => break,
        }
    }
    end
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ferrocup_java_parser::parse;
    use ferrocup_text::SourceText;

    use super::*;

    /// At Java 8, the full names of a reference are looked for among the imports. What is held for them
    /// has to grow with the reference, and not with its square.
    #[test]
    fn a_reference_of_many_words_takes_room_of_its_own_size() {
        let text = format!("/** {{@link {}b}} */ class A {{ }}", "a.".repeat(2_000));
        let text = Arc::new(SourceText::from_string(text).unwrap());
        let tree = parse(&text, JavaVersion::JAVA_8).unwrap().tree;
        let uses = used_names(&tree, &["absent".to_owned()]);
        let names = uses.names.iter().chain(&uses.full_names);
        let held: usize = names.map(String::len).sum();
        assert!(held < 2 * text.as_str().len(), "{held}");
    }

    /// A comment is read for a name that the code does not have, also when the comment has it in
    /// another form than the import: as an escape.
    #[test]
    fn a_comment_is_read_only_for_a_name_that_the_code_lacks() {
        let newest = JavaVersion::NEWEST;
        for (comment, version, wanted, is_read) in [
            ("/** {@link List} */", newest, "List", true),
            ("/** {@link List} */", newest, "Map", false),
            ("/** {@link §004cist} */", newest, "List", true),
            ("/** {@link List} */", newest, "A", false),
            // A character that a name ignores, and a backslash of Markdown.
            ("/** {@link Li\u{AD}st} */", newest, "List", true),
            ("/// [Li\\st]\n", newest, "List", true),
            // At Java 8 every comment is read.
            ("/** {@link List} */", JavaVersion::JAVA_8, "Map", true),
        ] {
            let comment = comment.replace('§', "\\u");
            let text = format!("{comment} class B {{ A a; }}");
            let text = Arc::new(SourceText::from_string(text).unwrap());
            let tree = parse(&text, version).unwrap().tree;
            let uses = used_names(&tree, &[wanted.to_owned()]);
            assert_eq!(uses.names.contains("List"), is_read, "{comment} {wanted}");
        }
    }
}
