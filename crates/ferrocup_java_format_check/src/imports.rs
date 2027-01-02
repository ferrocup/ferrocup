//! What is allowed of the imports of a file: that they are in another order, and that some are gone.
//!
//! `docs/design/format-style.md` says when, under "Sorting imports" and "Removing unused imports".

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::ops::{Bound, Range};

use ferrocup_config::FormatterSettings;
use ferrocup_java_doc::{
    DocComment, DocNode, DocProblemKind, NodeKind, PieceKind, parse_traditional,
};
use ferrocup_java_lexer::{UnitValue, name_text, units};
use ferrocup_java_syntax::{SyntaxKind, SyntaxToken, SyntaxTree};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::TextRange;

use crate::doc_comments::has_changing_space;
use crate::entries::Entry;
use crate::regions::touches_region;

/// Puts the imports of `before`, the entries of a file, in the order that they have in `after`, those
/// of the result, and takes out those that are gone, each with what the style has do so.
///
/// Where the style allows no such change, `before` stays as it is, and is not like `after`.
pub(crate) fn allow<'t>(
    (before_tree, before): (&'t SyntaxTree, &mut Vec<Entry<'t>>),
    (after_tree, after): (&'t SyntaxTree, &[Entry<'t>]),
    settings: &FormatterSettings,
) {
    if !settings.sort_imports && !settings.remove_unused_imports {
        return;
    }
    if let Some((tokens, entries)) = allowed((before_tree, before), (after_tree, after), settings) {
        before.splice(tokens, entries);
        let beneath = before.len().saturating_sub(1);
        if let Some(root) = before.first_mut() {
            root.beneath = beneath;
        }
    }
}

/// An import of the file with the comments that go with it.
#[derive(Debug, Default)]
struct Group<'e, 't> {
    /// The comments before the import that go with it.
    lead: Vec<&'e [Entry<'t>]>,
    import: &'e [Entry<'t>],
    trail: Vec<&'e [Entry<'t>]>,
}

/// The place in the list of the entries of the file that the imports and the comments around them
/// have, and what is allowed to stand there.
fn allowed<'t>(
    (before_tree, before): (&'t SyntaxTree, &[Entry<'t>]),
    (after_tree, after): (&'t SyntaxTree, &[Entry<'t>]),
    settings: &FormatterSettings,
) -> Option<(Range<usize>, Vec<Entry<'t>>)> {
    let (items, after_items) = (top_level(before), top_level(after));
    let first = items.iter().position(|item| is_import(item))?;
    let last = items.iter().rposition(|item| is_import(item))?;
    let is_code = |item: &&[Entry<'t>]| !is_comment(item);
    let start = items.iter().take(first).rposition(is_code);
    let start = start.map_or(0, |code| code + 1);
    let end = items.iter().skip(last + 1).position(is_code)?;
    let end = last + 1 + end;
    let version = before_tree.version();
    if documentation(&items, start, version) != documentation(&after_items, start, version) {
        return None;
    }
    // The code whose line the first comments may be on. Nothing is on it after a comment that is
    // laid out on lines of its own.
    let code_before = items.iter().take(start).rev();
    let code_before = code_before
        .take_while(|item| !is_doc_block(item))
        .find(|item| is_code(item) && !is_space(item));
    let section = Section::of(before_tree, code_before.copied(), items.get(start..end)?)?;
    let is_escape_next =
        section.rest.is_empty() && items.get(end).is_some_and(|item| is_space(item));
    // What is after the imports could come to stand beside this one.
    let before = items.iter().take(start).next_back();
    let is_escape_before = section.head.is_empty() && before.is_some_and(|item| is_space(item));
    if is_escape_next || is_escape_before || touches_region(before_tree, section.range()?, settings)
    {
        return None;
    }

    let after_imports: Vec<_> = after_items
        .into_iter()
        .filter(|item| is_import(item))
        .collect();
    let removal = settings
        .remove_unused_imports
        .then(|| Removal::of(after_tree));
    let (groups, before_all, after_all) = without_removed(
        before_tree,
        section.groups,
        &after_imports,
        removal.as_ref(),
    )?;
    let groups = in_order_of(before_tree, groups, &after_imports, settings.sort_imports)?;
    let grouped = groups.iter().flat_map(|group| {
        let lead = group.lead.iter().copied();
        lead.chain([group.import])
            .chain(group.trail.iter().copied())
    });
    let entries = section.head.into_iter().chain(before_all).chain(grouped);
    let entries = entries
        .chain(after_all)
        .chain(section.rest)
        .flatten()
        .cloned()
        .collect();
    let index = |item: usize| {
        1 + items
            .iter()
            .take(item)
            .map(|item| item.len())
            .sum::<usize>()
    };
    Some((index(start)..index(end), entries))
}

/// The imports of a file, and all comments between the code before them and the code after them.
struct Section<'e, 't> {
    /// The comments that go with no import, because they are at the head.
    head: Vec<&'e [Entry<'t>]>,
    groups: Vec<Group<'e, 't>>,
    /// The comments after the last import that do not go with it.
    rest: Vec<&'e [Entry<'t>]>,
}

impl<'e, 't> Section<'e, 't> {
    /// Reads the imports and the comments among `items`, which are after `code`. It is `None` when
    /// anything else is there, which goes with no import.
    fn of(
        tree: &SyntaxTree,
        code: Option<&'e [Entry<'t>]>,
        items: &[&'e [Entry<'t>]],
    ) -> Option<Self> {
        let mut section = Self {
            head: Vec::new(),
            groups: Vec::new(),
            rest: Vec::new(),
        };
        let mut previous = code;
        // Whether nothing but comments that stay on its line is after the last code.
        let mut is_on_line = true;
        for &item in items {
            let lines = previous.map_or(1, |previous| line_breaks(tree, previous, item));
            previous = Some(item);
            if is_import(item) {
                if item
                    .iter()
                    .any(|entry| is_space(std::slice::from_ref(entry)))
                {
                    return None;
                }
                if section.groups.is_empty() {
                    let lead = goes_with_first(tree, &section.rest, item);
                    let head = section.rest.len() - lead;
                    section.head.extend(section.rest.drain(..head));
                }
                section.groups.push(Group {
                    lead: std::mem::take(&mut section.rest),
                    import: item,
                    trail: Vec::new(),
                });
                is_on_line = true;
                continue;
            }
            if !is_comment(item) {
                return None;
            }
            // One that is not laid out on lines of its own stays on the line of a package
            // declaration, and may document what is after an import.
            let is_apart =
                is_documentation(item) && (!section.groups.is_empty() || is_doc_block(item));
            is_on_line &= lines == 0 && !is_apart;
            match section.groups.last_mut() {
                Some(group) if is_on_line => group.trail.push(item),
                None if is_on_line => section.head.push(item),
                _ => section.rest.push(item),
            }
        }
        Some(section)
    }

    /// The text from the first import to the last, with the comments that go with them.
    fn range(&self) -> Option<TextRange> {
        let (first, last) = (self.groups.first()?, self.groups.last()?);
        let start = first.lead.first().copied().unwrap_or(first.import);
        let end = last.trail.last().copied().unwrap_or(last.import);
        TextRange::new(start.first()?.range.start(), end.first()?.range.end())
    }
}

/// What is right in the node that the entries are of: each node with all that is in it, and each token.
pub(crate) fn top_level<'e, 't>(entries: &'e [Entry<'t>]) -> Vec<&'e [Entry<'t>]> {
    let mut items = Vec::new();
    let mut rest = entries.get(1..).unwrap_or_default();
    while let Some(first) = rest.first() {
        let Some((item, after)) = rest.split_at_checked(first.beneath + 1) else {
            break;
        };
        items.push(item);
        rest = after;
    }
    items
}

fn is_kind(item: &[Entry<'_>], kind: SyntaxKind) -> bool {
    item.first().is_some_and(|entry| entry.kind == kind)
}

fn is_import(item: &[Entry<'_>]) -> bool {
    is_kind(item, SyntaxKind::ImportDecl)
}

pub(crate) fn is_comment(item: &[Entry<'_>]) -> bool {
    item.first().is_some_and(|entry| entry.kind.is_comment())
}

/// Whether an item is whitespace, which is listed only when it is an escape.
pub(crate) fn is_space(item: &[Entry<'_>]) -> bool {
    is_kind(item, SyntaxKind::Whitespace) || is_kind(item, SyntaxKind::LineTerminator)
}

/// Whether an item is a documentation comment. A `///` line is one only where it documents a declaration.
fn is_documentation(item: &[Entry<'_>]) -> bool {
    is_kind(item, SyntaxKind::DocComment) || item.first().is_some_and(Entry::documents)
}

/// Whether an item is a documentation comment that is laid out on lines of its own. One that starts
/// with a further `*`, or with `///`, can be on the line of what is before it.
pub(crate) fn is_doc_block(item: &[Entry<'_>]) -> bool {
    is_kind(item, SyntaxKind::DocComment)
        && item
            .first()
            .is_some_and(|entry| !entry.text.starts_with("/***"))
}

/// For what is in the file from the item at `start` on, up to the first declaration that is neither
/// an import nor a `;`: the documentation comments right before each item that is no import. Before a `;`,
/// each `///` line is one from Java 23.
fn documentation<'e>(
    items: &[&'e [Entry<'_>]],
    start: usize,
    version: JavaVersion,
) -> Vec<Vec<&'e str>> {
    let mut found = Vec::new();
    let mut comments = Vec::new();
    for item in items.iter().skip(start) {
        let Some(entry) = item.first() else {
            continue;
        };
        match entry.kind {
            SyntaxKind::DocComment => comments.push(entry),
            SyntaxKind::DocLineComment if version >= JavaVersion::JAVA_23 => {
                comments.push(entry);
            }
            kind if kind.is_comment() => {}
            SyntaxKind::ImportDecl => comments.clear(),
            // Nothing is documented at the end of the file.
            SyntaxKind::Eof => break,
            kind => {
                if kind != SyntaxKind::Semi {
                    comments.retain(|comment: &&Entry<'_>| {
                        comment.kind == SyntaxKind::DocComment || comment.documents()
                    });
                }
                found.push(comments.drain(..).map(|comment| &*comment.text).collect());
                if kind != SyntaxKind::Semi {
                    break;
                }
            }
        }
    }
    found
}

/// The first declaration of the file and that of the result, when a JDK reads other documentation for the
/// two.
///
/// The JDK looks right before the declaration when a package or an import is above it. When neither is,
/// JDK 21 and later look before the first token of the file, which can be a `;`. They read the files of
/// older versions too, so this holds at each version. A `///` still counts from Java 23 only.
pub(crate) fn first_documentation_changed(
    version: JavaVersion,
    before: &[Entry<'_>],
    after: &[Entry<'_>],
) -> Option<(TextRange, TextRange)> {
    let (file, result) = (
        FirstDeclaration::of(version, before)?,
        FirstDeclaration::of(version, after)?,
    );
    (file.comments != result.comments).then_some((file.range, result.range))
}

/// The first declaration of a file that is no package, no import and no `;`.
struct FirstDeclaration<'e> {
    range: TextRange,
    /// The documentation comments at the place where JDK 21 looks for its documentation.
    comments: Vec<&'e str>,
}

impl<'e> FirstDeclaration<'e> {
    fn of(version: JavaVersion, entries: &'e [Entry<'_>]) -> Option<Self> {
        let mut has_head = false;
        // The comments right before the item at hand, and those before the first token.
        let mut comments = Vec::new();
        let mut at_start = None;
        let mut index = 1;
        while let Some(entry) = entries.get(index) {
            index += entry.beneath + 1;
            let is_line = entry.kind == SyntaxKind::DocLineComment;
            match entry.kind {
                SyntaxKind::DocComment => comments.push(entry),
                _ if is_line && version >= JavaVersion::JAVA_23 => comments.push(entry),
                kind if kind.is_comment() || is_space(std::slice::from_ref(entry)) => {}
                SyntaxKind::Eof => return None,
                SyntaxKind::PackageDecl | SyntaxKind::ImportDecl => {
                    has_head = true;
                    comments.clear();
                }
                SyntaxKind::Semi => {
                    let before = std::mem::take(&mut comments);
                    at_start.get_or_insert(before);
                }
                _ => {
                    comments.retain(|comment: &&Entry<'_>| {
                        comment.kind == SyntaxKind::DocComment || comment.documents()
                    });
                    let read = at_start.filter(|_| !has_head).unwrap_or(comments);
                    return Some(Self {
                        range: entry.range,
                        comments: read.into_iter().map(|comment| &*comment.text).collect(),
                    });
                }
            }
        }
        None
    }
}

/// How many of the comments before the first import go with it: those after the last empty line and the last
/// documentation comment.
fn goes_with_first(tree: &SyntaxTree, comments: &[&[Entry<'_>]], import: &[Entry<'_>]) -> usize {
    let mut next = import;
    let mut count = 0;
    for comment in comments.iter().rev() {
        if is_documentation(comment) || line_breaks(tree, comment, next) > 1 {
            break;
        }
        next = comment;
        count += 1;
    }
    count
}

/// The line breaks that are written out between two items that are next to each other. When a `;` is
/// gone between the two, those on its sides do not add up.
pub(crate) fn line_breaks(tree: &SyntaxTree, before: &[Entry<'_>], after: &[Entry<'_>]) -> usize {
    let (Some(before), Some(after)) = (before.first(), after.first()) else {
        return 0;
    };
    let tokens =
        std::iter::successors(tree.token_at(after.range.start()), |token| token.previous());
    let between = tokens
        .skip(1)
        .take_while(|token| token.range().start() >= before.range.end());
    let (mut most, mut count) = (0, 0);
    for token in between {
        if !token.is_skipped() {
            count = 0;
        } else if token.kind() == SyntaxKind::LineTerminator && token.text().contains(['\n', '\r'])
        {
            count += 1;
        }
        most = most.max(count);
    }
    most
}

/// The imports that stay, and the comments of the imports that are gone which are before all of them
/// and after all of them.
type Staying<'e, 't> = (
    Vec<Group<'e, 't>>,
    Vec<&'e [Entry<'t>]>,
    Vec<&'e [Entry<'t>]>,
);

fn has_documentation(comments: &[&[Entry<'_>]]) -> bool {
    comments.iter().any(|comment| is_documentation(comment))
}

/// Gives the comments of imports that are gone to the last import before them that stays.
fn pass_back<'e, 't>(
    comments: &mut Vec<&'e [Entry<'t>]>,
    staying: &mut [Group<'e, 't>],
    led: &mut Vec<&'e [Entry<'t>]>,
) {
    match staying.last_mut() {
        Some(before) => before.trail.append(comments),
        None => led.append(comments),
    }
}

/// The imports of the file that the result has. The comments of one that it does not have go with
/// the one before it that it has, after that one's own, and those with none before them are given
/// apart. Where a documentation comment is among those of a run of such imports, they all go with the
/// one after the run, and after all when there is none. It is `None` when an import is gone that may
/// not go, and when the result has one that the file does not.
fn without_removed<'e, 't>(
    tree: &SyntaxTree,
    groups: Vec<Group<'e, 't>>,
    after: &[&[Entry<'t>]],
    removal: Option<&Removal>,
) -> Option<Staying<'e, 't>> {
    let own = (tree.version().number() == 8).then(|| own_types(tree));
    let mut unseen: HashMap<Key<'_>, usize> = HashMap::new();
    for import in after {
        *unseen.entry(key(import)).or_default() += 1;
    }
    let mut staying: Vec<Group<'_, '_>> = Vec::new();
    let mut led = Vec::new();
    // The comments of the imports that are gone, since the last one that stays.
    let mut left = Vec::new();
    // What the imports that stay say, up to the one at hand.
    let mut earlier = HashSet::new();
    for mut group in groups {
        if let Some(count) = unseen
            .get_mut(&key(group.import))
            .filter(|count| **count > 0)
        {
            *count -= 1;
            earlier.insert(Import::of(tree, group.import));
            if has_documentation(&left) {
                left.append(&mut group.lead);
                group.lead = std::mem::take(&mut left);
            } else {
                pass_back(&mut left, &mut staying, &mut led);
            }
            staying.push(group);
            continue;
        }
        let import = Import::of(tree, group.import);
        let removal = removal?;
        if !earlier.contains(&import) && !removal.adds_nothing(&import) {
            // For one of a member, the javac of Java 8 may read a type before it knows all of the file.
            let is_read_early = own.as_ref().is_some_and(|own| import.is_of_member(own));
            if is_read_early || !removal.is_unused(&import) {
                return None;
            }
        }
        left.append(&mut group.lead);
        let inside = group.import.iter().filter(|entry| entry.kind.is_comment());
        left.extend(inside.map(std::slice::from_ref));
        left.append(&mut group.trail);
    }
    let after_all = if has_documentation(&left) {
        std::mem::take(&mut left)
    } else {
        pass_back(&mut left, &mut staying, &mut led);
        Vec::new()
    };
    let is_whole = unseen.values().all(|&count| count == 0);
    is_whole.then_some((staying, led, after_all))
}

/// What two imports that are written with the same tokens and comments have both.
type Key<'e> = Vec<(SyntaxKind, &'e str)>;

fn key<'e>(import: &'e [Entry<'_>]) -> Key<'e> {
    let entries = import.iter();
    entries
        .map(|entry| (entry.kind, entry.written_text()))
        .collect()
}

/// The imports of the file in the order that `after` has them in, or `None` when that is another than
/// they had and may not be.
fn in_order_of<'e, 't>(
    tree: &SyntaxTree,
    groups: Vec<Group<'e, 't>>,
    after: &[&[Entry<'t>]],
    can_sort: bool,
) -> Option<Vec<Group<'e, 't>>> {
    let mut both = groups.iter().zip(after);
    if both.all(|(group, after)| key(group.import) == key(after)) {
        return Some(groups);
    }
    let read = |import: &[Entry<'t>]| Import::of(tree, import);
    let imports: Vec<_> = after.iter().map(|import| read(import)).collect();
    if !can_sort || !imports.is_sorted_by_key(Import::place) {
        return None;
    }
    if tree.version().number() == 8 {
        let before: Vec<_> = groups.iter().map(|group| read(group.import)).collect();
        if !has_same_meaning_at_8(tree, &before, &imports) {
            return None;
        }
    }
    let mut by_key: HashMap<Key<'_>, VecDeque<Group<'e, 't>>> = HashMap::new();
    for group in groups {
        by_key
            .entry(key(group.import))
            .or_default()
            .push_back(group);
    }
    let ordered = after
        .iter()
        .map(|import| by_key.get_mut(&key(import))?.pop_front());
    ordered.collect()
}

/// Whether the javac of Java 8 reads two orders of the same imports the same.
///
/// It looks into a type for an import of a member of it, and then knows only the imports before that
/// one. So there have to be the same ones. The style allows no other order at all with a static
/// import of what the file declares.
fn has_same_meaning_at_8(tree: &SyntaxTree, before: &[Import], after: &[Import]) -> bool {
    let own = own_types(tree);
    if after
        .iter()
        .any(|import| import.is_static() && import.is_own(&own))
    {
        return false;
    }
    // How many more of each import are so far in the one order than in the other.
    let mut more: HashMap<&Import, i32> = HashMap::new();
    before.iter().zip(after).all(|(before, after)| {
        if after.is_of_member(&own) && !(more.is_empty() && before == after) {
            return false;
        }
        for (import, change) in [(before, 1), (after, -1)] {
            let count = more.entry(import).or_default();
            *count += change;
            if *count == 0 {
                more.remove(import);
            }
        }
        true
    })
}

/// What an import says.
#[derive(Debug, PartialEq, Eq, Hash)]
struct Import {
    /// `static` or `module`.
    keyword: Option<SyntaxKind>,
    /// The words of the name.
    parts: Vec<String>,
    is_on_demand: bool,
}

impl Import {
    fn of(tree: &SyntaxTree, entries: &[Entry<'_>]) -> Self {
        let mut import = Self {
            keyword: None,
            parts: Vec::new(),
            is_on_demand: false,
        };
        for entry in entries {
            match entry.kind {
                SyntaxKind::StaticKw | SyntaxKind::ModuleKw => import.keyword = Some(entry.kind),
                SyntaxKind::Star => import.is_on_demand = true,
                SyntaxKind::Identifier | SyntaxKind::Underscore => {
                    let word = name_text(&entry.text, tree.version());
                    import.parts.push(word.into_owned());
                }
                _ => {}
            }
        }
        import
    }

    fn is_static(&self) -> bool {
        self.keyword == Some(SyntaxKind::StaticKw)
    }

    /// Its place in the style's order: its group, then its name as it is written.
    fn place(&self) -> (u8, String) {
        let group = match self.keyword {
            Some(SyntaxKind::StaticKw) => 0,
            Some(_) => 1,
            None => 2,
        };
        let star = self.is_on_demand.then_some("*");
        let words = self.parts.iter().map(String::as_str).chain(star);
        (group, words.collect::<Vec<_>>().join("."))
    }

    /// Whether it is of one of the types `own`, or of something in one.
    fn is_own(&self, own: &HashSet<Vec<String>>) -> bool {
        (1..=self.parts.len()).any(|words| {
            let start = self.parts.get(..words);
            start.is_some_and(|start| own.contains(start))
        })
    }

    /// Whether it may be of a member of a type. The name of a package starts with a lowercase letter.
    fn is_of_member(&self, own: &HashSet<Vec<String>>) -> bool {
        let last = usize::from(!self.is_on_demand);
        let mut words = self
            .parts
            .iter()
            .take(self.parts.len().saturating_sub(last));
        let has_type =
            words.any(|word| !word.starts_with(|first: char| first.is_ascii_lowercase()));
        has_type || self.is_static() || self.is_own(own)
    }
}

/// What the result says about which imports may be gone from it.
struct Removal {
    package: Option<Vec<String>>,
    /// The names that may stand for an import.
    names: HashSet<String>,
    /// The words of each longer name of a reference that may, at Java 8, or that starts with one that may.
    paths: BTreeSet<Vec<String>>,
}

impl Removal {
    fn of(tree: &SyntaxTree) -> Self {
        let (names, paths) = names(tree);
        Self {
            package: package(tree),
            names,
            paths,
        }
    }

    /// Whether the file has without an import what the import gives it.
    fn adds_nothing(&self, import: &Import) -> bool {
        let is_of_package = |parts: &[String]| self.package.as_deref() == Some(parts);
        import.keyword.is_none()
            && match import.parts.split_last() {
                _ if import.is_on_demand => {
                    import.parts == ["java", "lang"] || is_of_package(&import.parts)
                }
                Some((_, qualifier)) => is_of_package(qualifier),
                None => false,
            }
    }

    /// Whether an import is of one type or member whose name the file does not use.
    fn is_unused(&self, import: &Import) -> bool {
        !import.is_on_demand
            && import.keyword != Some(SyntaxKind::ModuleKw)
            && import
                .parts
                .last()
                .is_some_and(|name| !self.names.contains(name))
            && !self.is_in_a_path(&import.parts)
    }

    /// Whether a longer name of a reference is these words, or starts with them.
    fn is_in_a_path(&self, words: &[String]) -> bool {
        // Those that start with them come first of all that are not before them.
        let from = (Bound::Included(words), Bound::Unbounded);
        let mut paths = self.paths.range::<[String], _>(from);
        paths.next().is_some_and(|path| path.starts_with(words))
    }
}

/// The words of the name of the file's package.
fn package(tree: &SyntaxTree) -> Option<Vec<String>> {
    let mut children = tree.root().children();
    let package = children.find(|child| child.kind() == SyntaxKind::PackageDecl)?;
    let mut parts = package.children();
    let name = parts.find(|child| child.kind() == SyntaxKind::Name)?;
    Some(name.tokens().filter_map(word).collect())
}

/// The names of the types that a file declares, each after the words of its package.
fn own_types(tree: &SyntaxTree) -> HashSet<Vec<String>> {
    let package = package(tree).unwrap_or_default();
    let names = tree.root().children().filter_map(|declaration| {
        let mut children = declaration.children_with_tokens();
        children.find_map(|child| child.token().and_then(word))
    });
    names
        .map(|name| [package.clone(), vec![name]].concat())
        .collect()
}

/// The text of a token that is a name, as names are compared (JLS 3.8).
fn word(token: SyntaxToken<'_>) -> Option<String> {
    matches!(
        token.kind(),
        SyntaxKind::Identifier | SyntaxKind::Underscore
    )
    .then(|| name_text(token.text(), token.tree().version()).into_owned())
}

/// The names that may stand for an import somewhere outside the imports: in the code, or in a
/// documentation comment. The words of the longer names of its references are given apart.
fn names(tree: &SyntaxTree) -> (HashSet<String>, BTreeSet<Vec<String>>) {
    let mut names = HashSet::new();
    let mut paths = BTreeSet::new();
    // The last token that the grammar reads.
    let mut previous = None;
    let mut is_import = false;
    for token in tree.tokens() {
        match token.kind() {
            // A `///` line is no documentation before Java 23, and names nothing.
            SyntaxKind::DocLineComment if tree.version() < JavaVersion::JAVA_23 => {}
            SyntaxKind::DocComment | SyntaxKind::DocLineComment => {
                for (range, is_reference) in naming(token) {
                    add_words(token, range, is_reference, (&mut names, &mut paths));
                }
            }
            _ if token.is_skipped() => {}
            kind => {
                is_import |= kind == SyntaxKind::ImportKw;
                let is_member = matches!(previous, Some(SyntaxKind::Dot | SyntaxKind::ColonColon));
                if !is_import && !is_member && !is_defined(token) {
                    names.extend(word(token));
                }
                is_import &= kind != SyntaxKind::Semi;
                previous = Some(kind);
            }
        }
    }
    (names, paths)
}

/// Whether a name is what its construct declares, a label, or a member of what is before it, so that
/// no import can give it its meaning.
fn is_defined(name: SyntaxToken<'_>) -> bool {
    use SyntaxKind as Kind;
    let is_of_type = matches!(
        name.parent().kind(),
        Kind::ClassDecl
            | Kind::InterfaceDecl
            | Kind::EnumDecl
            | Kind::RecordDecl
            | Kind::AnnotationInterfaceDecl
            | Kind::TypeParameter
    );
    let is_of_member = matches!(
        name.parent().kind(),
        Kind::MethodDecl
            | Kind::ConstructorDecl
            | Kind::CompactConstructorDecl
            | Kind::EnumConstant
            | Kind::RecordComponent
            | Kind::FieldStep
            | Kind::CallStep
            | Kind::MethodRefStep
    );
    let is_of_variable = matches!(
        name.parent().kind(),
        Kind::VariableDeclarator
            | Kind::Parameter
            | Kind::CatchParameter
            | Kind::InferredParameter
            | Kind::TypePattern
    );
    let is_label = matches!(
        name.parent().kind(),
        Kind::LabeledStmt | Kind::BreakStmt | Kind::ContinueStmt
    );
    is_of_type || is_of_member || is_of_variable || is_label
}

/// The parts of a documentation comment that may name an import: all of a Markdown comment and of one
/// that is wrong in a way that hides something, and otherwise the references, and each tag that can
/// name a type in its text or that is not known. Each is given with whether it is a reference.
fn naming(comment: SyntaxToken<'_>) -> Vec<(TextRange, bool)> {
    let all = vec![(comment.range(), false)];
    if comment.kind() != SyntaxKind::DocComment {
        return all;
    }
    let tree = comment.tree();
    let Ok(read) = parse_traditional(tree.text(), comment.range(), tree.version()) else {
        return all;
    };
    let hides = |kind| {
        !matches!(
            kind,
            DocProblemKind::MalformedEntity | DocProblemKind::MalformedHtml
        )
    };
    let mut problems = read.problems().iter();
    if problems.any(|problem| hides(problem.kind)) || has_newer_markup(comment, &read) {
        return all;
    }
    let nodes = read.nodes().filter(|node| match node.kind() {
        NodeKind::Reference => true,
        NodeKind::BlockTag | NodeKind::InlineTag => {
            let name = node.pieces().find(|piece| piece.kind() == PieceKind::Name);
            let name = name.map_or("", |name| name.text());
            let is_block = node.kind() == NodeKind::BlockTag;
            let mut known = WITHOUT_OTHER_NAMES.iter();
            let is_known = known.any(|&(tag, since)| {
                tag == name && (tree.version() >= since || (is_block && tag == "return"))
            });
            !is_known || has_tag_as_text(*node, name, comment)
        }
        _ => false,
    });
    nodes
        .map(|node| (node.range(), node.kind() == NodeKind::Reference))
        .collect()
}

/// The tags that name a type only as a reference, each with the first version that reads it so. A newer
/// JDK may read the comment, and finds references in a tag that the version takes for text.
/// `{@snippet}` and `{@inheritDoc}` are none of them, and `return` is for the one in braces.
const WITHOUT_OTHER_NAMES: [(&str, JavaVersion); 25] = [
    ("author", JavaVersion::OLDEST),
    ("code", JavaVersion::OLDEST),
    ("deprecated", JavaVersion::OLDEST),
    ("docRoot", JavaVersion::OLDEST),
    ("exception", JavaVersion::OLDEST),
    ("hidden", JavaVersion::OLDEST),
    ("index", JavaVersion::JAVA_9),
    ("link", JavaVersion::OLDEST),
    ("linkplain", JavaVersion::OLDEST),
    ("literal", JavaVersion::OLDEST),
    ("param", JavaVersion::OLDEST),
    ("provides", JavaVersion::JAVA_9),
    ("return", JavaVersion::JAVA_16),
    ("see", JavaVersion::OLDEST),
    ("serial", JavaVersion::OLDEST),
    ("serialData", JavaVersion::OLDEST),
    ("serialField", JavaVersion::OLDEST),
    ("since", JavaVersion::OLDEST),
    // It can be text to a newer JDK until then, in a value or after a name.
    ("spec", JavaVersion::JAVA_24),
    ("summary", JavaVersion::JAVA_10),
    ("systemProperty", JavaVersion::JAVA_12),
    ("throws", JavaVersion::OLDEST),
    ("uses", JavaVersion::JAVA_9),
    ("value", JavaVersion::OLDEST),
    ("version", JavaVersion::OLDEST),
];

/// Whether the JDK of the version reads a tag in the text of this one as text, which it is not from 17
/// on. In `{@code}` and `{@literal}` it is always text.
fn has_tag_as_text(tag: DocNode<'_>, name: &str, comment: SyntaxToken<'_>) -> bool {
    tag.kind() == NodeKind::InlineTag
        && comment.tree().version() < JavaVersion::JAVA_17
        && !matches!(name, "code" | "literal")
        && translated(comment, tag.range()).matches("{@").count() > 1
}

/// Whether a comment has a CDATA section, a doctype or the name of an attribute with a `-`, that is text
/// to the JDK of the version. To a newer one it can hide a reference, or end what hides one. White space
/// that says something else once the comment is moved can do the same.
fn has_newer_markup(comment: SyntaxToken<'_>, read: &DocComment) -> bool {
    let text = translated(comment, comment.range()).to_ascii_uppercase();
    let newer = [
        ("<!DOCTYPE", JavaVersion::JAVA_10),
        ("<![CDATA[", JavaVersion::JAVA_20),
    ];
    has_changing_space(&text)
        || newer
            .iter()
            .any(|&(mark, since)| comment.tree().version() < since && text.contains(mark))
        || comment.tree().version() == JavaVersion::JAVA_8
            && !read.problems().is_empty()
            // The marks of an attribute with a `-` in its name, in any order: tags can be sorted.
            && ['-', '='].iter().all(|mark| text.contains(*mark))
}

/// The characters of a part of a comment, with its Unicode escapes translated.
fn translated(comment: SyntaxToken<'_>, range: TextRange) -> String {
    let units = units(comment.tree().text(), range);
    let characters = units.into_iter().flatten().map(|unit| match unit.value {
        UnitValue::Character(character) => character,
        UnitValue::Surrogate(_) => ' ',
    });
    characters.collect()
}

/// Adds the words of a part of a comment, with its Unicode escapes translated.
///
/// A word ends at a character of ASCII that can be in no name. It may end at any other character that
/// is no letter and no digit, so what is between two of those is added too. In a reference, a word right
/// after a `.` or a `#` is a member of what is before it, and the words of such a name are kept together
/// too, at Java 8.
fn add_words(
    comment: SyntaxToken<'_>,
    range: TextRange,
    is_reference: bool,
    (names, paths): (&mut HashSet<String>, &mut BTreeSet<Vec<String>>),
) {
    let version = comment.tree().version();
    let text = translated(comment, range);
    let is_letter = |part: char| part.is_alphanumeric() || part == '_' || part == '$';
    let mut before = None;
    let mut path = Vec::new();
    let mut end = |path: &mut Vec<String>| {
        let path = std::mem::take(path);
        // The JDK of version 8 finds a type by its full name only with an import of it.
        if is_reference && version == JavaVersion::JAVA_8 && path.len() > 1 {
            paths.insert(path);
        }
    };
    for word in text.split_inclusive(|part: char| part.is_ascii() && !is_letter(part)) {
        let sign = word
            .chars()
            .next_back()
            .filter(|part| part.is_ascii() && !is_letter(*part));
        let word = sign.map_or(word, |sign| word.trim_end_matches(sign));
        let is_member = is_reference && matches!(before, Some('.' | '#'));
        if !matches!(before, Some('.' | '#')) {
            end(&mut path);
        }
        path.push(name_text(word, version).into_owned());
        before = sign;
        if is_member {
            continue;
        }
        names.insert(name_text(word, version).into_owned());
        names.extend(word.split(|part| !is_letter(part)).map(str::to_owned));
    }
    end(&mut path);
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
        let (names, paths) = names(&tree);
        let held: usize = names
            .iter()
            .chain(paths.iter().flatten())
            .map(String::len)
            .sum();
        assert!(held < 2 * text.as_str().len(), "{held}");
    }
}
