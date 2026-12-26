//! Writes the kinds of token and of node, and the typed views, from the grammar description,
//! `java.grammar` in `crates/ferrocup_java_syntax`.
//!
//! With no option it writes the generated files. With `--check` it writes nothing, and fails when a
//! committed file differs from what it would write.
#![expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::print_stderr,
    reason = "a tool that starts a program, reads and writes files of the repository, and says what went wrong"
)]

mod description;
mod kinds;
mod roles;
mod rule;
mod views;

use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::{env, fs, thread};

const DESCRIPTION: &str = "crates/ferrocup_java_syntax/java.grammar";
const TOKEN_KINDS: &str = "crates/ferrocup_java_lexer/src/generated/token_kinds.rs";
const SYNTAX_KINDS: &str = "crates/ferrocup_java_syntax/src/generated/kinds.rs";
const VIEWS: &str = "crates/ferrocup_java_syntax/src/generated/views.rs";

/// A generated file: its path from the root of the repository, and its text.
type Generated = (&'static str, String);

fn main() -> ExitCode {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    let check = match arguments.as_slice() {
        [] => false,
        [option] if option == "--check" => true,
        _ => {
            eprintln!("usage: ferrocup_tool_grammar [--check]");
            return ExitCode::from(2);
        }
    };
    match run(check) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(check: bool) -> Result<(), String> {
    let root = root()?;
    let text = fs::read_to_string(root.join(DESCRIPTION))
        .map_err(|error| format!("cannot read {DESCRIPTION}: {error}"))?;
    let files = generate(&root, &text)?;
    if check {
        let stale = out_of_date(&files, |path| fs::read(root.join(path)))?;
        if !stale.is_empty() {
            return Err(format!(
                "out of date with {DESCRIPTION}: {}. Run `just generate`.",
                stale.join(", ")
            ));
        }
    } else {
        for (path, text) in &files {
            fs::write(root.join(path), text)
                .map_err(|error| format!("cannot write {path}: {error}"))?;
        }
    }
    Ok(())
}

/// The root of the repository, three folders above this package.
///
/// Cargo says where the package is each time it runs the tool. The place it was compiled in is not
/// used: with a target folder that two checkouts share, that could be the other checkout.
fn root() -> Result<PathBuf, String> {
    env::var_os("CARGO_MANIFEST_DIR")
        .map(|package| Path::new(&package).join("../../.."))
        .ok_or_else(|| {
            "run this tool with `cargo run`, which says where the repository is".to_owned()
        })
}

/// Makes every generated file from the text of a description.
fn generate(root: &Path, text: &str) -> Result<Vec<Generated>, String> {
    let description = description::read(text).map_err(|error| format!("{DESCRIPTION}: {error}"))?;
    let views = views::views(&description).map_err(|error| format!("{DESCRIPTION}: {error}"))?;
    [
        (TOKEN_KINDS, kinds::token_kinds(&description)),
        (SYNTAX_KINDS, kinds::syntax_kinds(&description)),
        (VIEWS, Ok(views)),
    ]
    .into_iter()
    .map(|(path, text)| {
        let text = text.map_err(|error| format!("cannot make {path}: {error}"))?;
        let text = format(root, text).map_err(|error| format!("cannot format {path}: {error}"))?;
        Ok((path, text))
    })
    .collect()
}

/// The paths of the files whose committed text is not the generated one. A file that is missing is
/// one of them.
fn out_of_date(
    files: &[Generated],
    read: impl Fn(&str) -> io::Result<Vec<u8>>,
) -> Result<Vec<&'static str>, String> {
    let mut stale = Vec::new();
    for (path, text) in files {
        match read(path) {
            Ok(committed) if committed == text.as_bytes() => {}
            Ok(_) => stale.push(*path),
            Err(error) if error.kind() == io::ErrorKind::NotFound => stale.push(*path),
            Err(error) => return Err(format!("cannot read {path}: {error}")),
        }
    }
    Ok(stale)
}

/// Lays out Rust code with rustfmt. It runs in the root of the repository, so it is the rustfmt of
/// the toolchain pinned there, with the settings of the `rustfmt.toml` there.
fn format(root: &Path, text: String) -> io::Result<String> {
    let mut rustfmt = Command::new("rustfmt")
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let stdin = rustfmt.stdin.take();
    // A thread of its own writes, so that neither side waits for the other with a full pipe.
    let writer = thread::spawn(move || match stdin {
        Some(mut stdin) => stdin.write_all(text.as_bytes()),
        None => Ok(()),
    });
    let output = rustfmt.wait_with_output()?;
    let written = writer
        .join()
        .unwrap_or_else(|_| Err(io::Error::other("the thread that writes to rustfmt failed")));
    if !output.status.success() {
        return Err(io::Error::other("rustfmt failed"));
    }
    written?;
    String::from_utf8(output.stdout).map_err(io::Error::other)
}

#[cfg(test)]
mod tests {
    use std::io;

    use expect_test::{Expect, expect};

    use super::{generate, out_of_date, root};

    const SMALL: &str = "\
/// Spaces.
token Space skipped
/// `class`.
token ClassKw 'class'
/// `<`.
token Lt '<'
token Name

/// `of`.
///
/// Only in some places.
contextual OfKw 'of'
/// `non-sealed`.
contextual NonSealedKw 'non-sealed'

/// What a side starts with.
tokens SideStart = '<' | 'of'

/// The whole file.
node File = (first:Side | 'class' Pair+)? SideStart*
/// Two sides.
node Pair = left:Side '<' right:Side (name:Name name:Name)?
node Leaf = Name
/// `a < b of c`, with roles that take the same kinds.
node Three = first:Side sign:SideStart second:Side ('class' third:Side)?
/// Anything at all.
node Error
/// A side.
enum Side = Leaf | Pair
";

    fn check(index: usize, expected: &Expect) {
        let files = generate(&root().unwrap(), SMALL).unwrap();
        expected.assert_eq(&files[index].1);
    }

    #[test]
    fn the_lexers_file() {
        check(
            0,
            &expect![[r#"
            // Generated by tools/stable/grammar from crates/ferrocup_java_syntax/java.grammar. Never edit this
            // file: change the description, and run `just generate`.

            /// The kind of a token that the lexer gives.
            #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
            #[repr(u8)]
            pub enum TokenKind {
                /// Spaces.
                Space,

                /// `class`.
                ClassKw,

                /// `<`.
                Lt,

                Name,
            }

            impl TokenKind {
                /// Every kind, in order.
                pub const ALL: &[Self] = &[Self::Space, Self::ClassKw, Self::Lt, Self::Name];

                /// The text of a token of this kind, or `None` when it varies. A token written with Unicode
                /// escapes, or a word with ignorable characters in it, has another text in the file.
                pub const fn fixed_text(self) -> Option<&'static str> {
                    match self {
                        Self::ClassKw => Some("class"),
                        Self::Lt => Some("<"),
                        Self::Space | Self::Name => None,
                    }
                }

                /// The kind of a reserved word, or of `true`, `false` or `null`. It is `None` for any other
                /// text, a contextual keyword included.
                pub fn from_word(word: &str) -> Option<Self> {
                    match word {
                        "class" => Some(Self::ClassKw),
                        _ => None,
                    }
                }
            }

            /// A word that is a keyword only in some places. The lexer gives it as an identifier.
            #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
            #[repr(u8)]
            pub enum ContextualKeyword {
                /// `of`.
                ///
                /// Only in some places.
                OfKw,

                /// `non-sealed`.
                NonSealedKw,
            }

            impl ContextualKeyword {
                /// Every contextual keyword, in order.
                pub const ALL: &[Self] = &[Self::OfKw, Self::NonSealedKw];

                /// The keyword as it is written.
                pub const fn text(self) -> &'static str {
                    match self {
                        Self::OfKw => "of",
                        Self::NonSealedKw => "non-sealed",
                    }
                }

                /// The keyword that the text of one name spells. A keyword that is more than one token is
                /// never the answer.
                pub fn from_word(word: &str) -> Option<Self> {
                    match word {
                        "of" => Some(Self::OfKw),
                        _ => None,
                    }
                }
            }
        "#]],
        );
    }

    #[test]
    fn the_syntax_trees_file() {
        check(
            1,
            &expect![[r#"
                // Generated by tools/stable/grammar from crates/ferrocup_java_syntax/java.grammar. Never edit this
                // file: change the description, and run `just generate`.

                use ferrocup_java_lexer::{ContextualKeyword, TokenKind};

                /// The kind of a token or of a node in a syntax tree: first the kinds of token that the lexer
                /// gives, in its order, then one for each contextual keyword, and then the kinds of node.
                #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
                #[repr(u16)]
                pub enum SyntaxKind {
                    /// Spaces.
                    Space,

                    /// `class`.
                    ClassKw,

                    /// `<`.
                    Lt,

                    Name,

                    /// `of`.
                    ///
                    /// Only in some places.
                    OfKw,

                    /// `non-sealed`.
                    NonSealedKw,

                    /// The whole file.
                    File,

                    /// Two sides.
                    Pair,

                    Leaf,

                    /// `a < b of c`, with roles that take the same kinds.
                    Three,

                    /// Anything at all.
                    Error,
                }

                impl SyntaxKind {
                    /// Every kind, in order.
                    pub const ALL: &[Self] = &[
                        Self::Space,
                        Self::ClassKw,
                        Self::Lt,
                        Self::Name,
                        Self::OfKw,
                        Self::NonSealedKw,
                        Self::File,
                        Self::Pair,
                        Self::Leaf,
                        Self::Three,
                        Self::Error,
                    ];

                    /// The first kind of a contextual keyword. Every kind that the lexer gives is before it.
                    pub(crate) const FIRST_CONTEXTUAL: Self = Self::OfKw;

                    /// The first kind of a node. Every kind of a token is before it.
                    pub(crate) const FIRST_NODE: Self = Self::File;

                    /// The kind of a token as the lexer gave it.
                    pub const fn from_token_kind(kind: TokenKind) -> Self {
                        match kind {
                            TokenKind::Space => Self::Space,
                            TokenKind::ClassKw => Self::ClassKw,
                            TokenKind::Lt => Self::Lt,
                            TokenKind::Name => Self::Name,
                        }
                    }

                    /// The kind of a token that is read as a contextual keyword.
                    pub const fn from_contextual_keyword(keyword: ContextualKeyword) -> Self {
                        match keyword {
                            ContextualKeyword::OfKw => Self::OfKw,
                            ContextualKeyword::NonSealedKw => Self::NonSealedKw,
                        }
                    }

                    /// The text of this kind, or `None` when it varies. A token written with Unicode escapes, or
                    /// a word with ignorable characters in it, has another text in the file.
                    pub const fn fixed_text(self) -> Option<&'static str> {
                        match self {
                            Self::ClassKw => Some("class"),
                            Self::Lt => Some("<"),
                            Self::OfKw => Some("of"),
                            Self::NonSealedKw => Some("non-sealed"),
                            _ => None,
                        }
                    }

                    /// Whether the grammar does not read a token of this kind: whitespace, a line terminator, a
                    /// comment, or text that starts no token.
                    pub const fn is_skipped(self) -> bool {
                        matches!(self, Self::Space)
                    }

                    /// Whether the rule of this kind of node names the other kind, of a node or of a token that
                    /// is not skipped. A node with no rule may hold any.
                    pub(crate) const fn may_hold(self, child: Self) -> bool {
                        match self {
                            Self::File => matches!(
                                child,
                                Self::Leaf | Self::Pair | Self::ClassKw | Self::Lt | Self::OfKw
                            ),
                            Self::Pair => matches!(child, Self::Leaf | Self::Pair | Self::Lt | Self::Name),
                            Self::Leaf => matches!(child, Self::Name),
                            Self::Three => matches!(
                                child,
                                Self::Leaf | Self::Pair | Self::Lt | Self::OfKw | Self::ClassKw
                            ),
                            Self::Error => true,
                            _ => false,
                        }
                    }
                }

                /// The sets of kinds of token that the description names.
                pub mod token_sets {
                    use super::SyntaxKind;
                    use crate::TokenSet;

                    /// What a side starts with.
                    pub const SIDE_START: TokenSet = TokenSet::new(&[SyntaxKind::Lt, SyntaxKind::OfKw]);
                }
            "#]],
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        clippy::needless_raw_string_hashes,
        reason = "it is one snapshot, of a view of each sort, as expect-test writes it"
    )]
    fn the_typed_views() {
        check(
            2,
            &expect![[r#"
                // Generated by tools/stable/grammar from crates/ferrocup_java_syntax/java.grammar. Never edit this
                // file: change the description, and run `just generate`.

                use crate::SyntaxToken;
                use crate::TokenSet;
                use crate::ast::{self, Anchor, TypedNode, TypedNodes, TypedTokens};
                use crate::generated::kinds::token_sets;
                use crate::{SyntaxKind, SyntaxNode};

                /// The whole file.
                ///
                /// ```text
                /// File = (first:Side | 'class' Pair+)? SideStart*
                /// ```
                #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
                pub struct File<'t>(SyntaxNode<'t>);

                impl<'t> TypedNode<'t> for File<'t> {
                    fn can_cast(kind: SyntaxKind) -> bool {
                        kind == SyntaxKind::File
                    }

                    fn cast(node: SyntaxNode<'t>) -> Option<Self> {
                        Self::can_cast(node.kind()).then_some(Self(node))
                    }

                    fn syntax(self) -> SyntaxNode<'t> {
                        self.0
                    }
                }

                impl<'t> File<'t> {
                    /// The [`Side`] of the role `first`.
                    pub fn first(self) -> Option<Side<'t>> {
                        ast::nodes(
                            self.0,
                            None,
                            &[Anchor {
                                kinds: const { TokenSet::new(&[SyntaxKind::ClassKw]) },
                                nth: 0,
                            }],
                        )
                        .next()
                    }

                    /// Each [`Pair`] of the role `pairs`.
                    pub fn pairs(self) -> TypedNodes<'t, Pair<'t>> {
                        ast::nodes(
                            self.0,
                            Some(Anchor {
                                kinds: const { TokenSet::new(&[SyntaxKind::ClassKw]) },
                                nth: 0,
                            }),
                            &[],
                        )
                    }
                }

                /// Two sides.
                ///
                /// ```text
                /// Pair = left:Side '<' right:Side (name:Name name:Name)?
                /// ```
                #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
                pub struct Pair<'t>(SyntaxNode<'t>);

                impl<'t> TypedNode<'t> for Pair<'t> {
                    fn can_cast(kind: SyntaxKind) -> bool {
                        kind == SyntaxKind::Pair
                    }

                    fn cast(node: SyntaxNode<'t>) -> Option<Self> {
                        Self::can_cast(node.kind()).then_some(Self(node))
                    }

                    fn syntax(self) -> SyntaxNode<'t> {
                        self.0
                    }
                }

                impl<'t> Pair<'t> {
                    /// The [`Side`] of the role `left`.
                    pub fn left(self) -> Option<Side<'t>> {
                        ast::nodes(
                            self.0,
                            None,
                            &[Anchor {
                                kinds: const { TokenSet::new(&[SyntaxKind::Lt]) },
                                nth: 0,
                            }],
                        )
                        .next()
                    }

                    /// The [`Side`] of the role `right`.
                    pub fn right(self) -> Option<Side<'t>> {
                        ast::nodes(
                            self.0,
                            Some(Anchor {
                                kinds: const { TokenSet::new(&[SyntaxKind::Lt]) },
                                nth: 0,
                            }),
                            &[],
                        )
                        .next()
                    }

                    /// Each token of the role `name`: [`Name`](SyntaxKind::Name).
                    pub fn name(self) -> TypedTokens<'t> {
                        ast::tokens(
                            self.0,
                            const { TokenSet::new(&[SyntaxKind::Name]) },
                            None,
                            &[],
                        )
                    }
                }

                /// ```text
                /// Leaf = Name
                /// ```
                #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
                pub struct Leaf<'t>(SyntaxNode<'t>);

                impl<'t> TypedNode<'t> for Leaf<'t> {
                    fn can_cast(kind: SyntaxKind) -> bool {
                        kind == SyntaxKind::Leaf
                    }

                    fn cast(node: SyntaxNode<'t>) -> Option<Self> {
                        Self::can_cast(node.kind()).then_some(Self(node))
                    }

                    fn syntax(self) -> SyntaxNode<'t> {
                        self.0
                    }
                }

                /// `a < b of c`, with roles that take the same kinds.
                ///
                /// ```text
                /// Three = first:Side sign:SideStart second:Side ('class' third:Side)?
                /// ```
                #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
                pub struct Three<'t>(SyntaxNode<'t>);

                impl<'t> TypedNode<'t> for Three<'t> {
                    fn can_cast(kind: SyntaxKind) -> bool {
                        kind == SyntaxKind::Three
                    }

                    fn cast(node: SyntaxNode<'t>) -> Option<Self> {
                        Self::can_cast(node.kind()).then_some(Self(node))
                    }

                    fn syntax(self) -> SyntaxNode<'t> {
                        self.0
                    }
                }

                impl<'t> Three<'t> {
                    /// The [`Side`] of the role `first`.
                    pub fn first(self) -> Option<Side<'t>> {
                        ast::nodes(
                            self.0,
                            None,
                            &[Anchor {
                                kinds: token_sets::SIDE_START,
                                nth: 0,
                            }],
                        )
                        .next()
                    }

                    /// The token of the role `sign`: `<`, `of`.
                    pub fn sign(self) -> Option<SyntaxToken<'t>> {
                        ast::tokens(self.0, token_sets::SIDE_START, None, &[]).next()
                    }

                    /// The [`Side`] of the role `second`.
                    pub fn second(self) -> Option<Side<'t>> {
                        ast::nodes(
                            self.0,
                            Some(Anchor {
                                kinds: token_sets::SIDE_START,
                                nth: 0,
                            }),
                            &[Anchor {
                                kinds: const { TokenSet::new(&[SyntaxKind::ClassKw]) },
                                nth: 0,
                            }],
                        )
                        .next()
                    }

                    /// The [`Side`] of the role `third`.
                    pub fn third(self) -> Option<Side<'t>> {
                        ast::nodes(
                            self.0,
                            Some(Anchor {
                                kinds: const { TokenSet::new(&[SyntaxKind::ClassKw]) },
                                nth: 0,
                            }),
                            &[],
                        )
                        .next()
                    }
                }

                /// Anything at all.
                #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
                pub struct Error<'t>(SyntaxNode<'t>);

                impl<'t> TypedNode<'t> for Error<'t> {
                    fn can_cast(kind: SyntaxKind) -> bool {
                        kind == SyntaxKind::Error
                    }

                    fn cast(node: SyntaxNode<'t>) -> Option<Self> {
                        Self::can_cast(node.kind()).then_some(Self(node))
                    }

                    fn syntax(self) -> SyntaxNode<'t> {
                        self.0
                    }
                }

                /// A side.
                #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
                pub enum Side<'t> {
                    /// [`Leaf`]
                    Leaf(Leaf<'t>),
                    /// [`Pair`]
                    Pair(Pair<'t>),
                }

                impl<'t> TypedNode<'t> for Side<'t> {
                    fn can_cast(kind: SyntaxKind) -> bool {
                        matches!(kind, SyntaxKind::Leaf | SyntaxKind::Pair)
                    }

                    fn cast(node: SyntaxNode<'t>) -> Option<Self> {
                        Leaf::cast(node)
                            .map(Self::Leaf)
                            .or_else(|| Pair::cast(node).map(Self::Pair))
                    }

                    fn syntax(self) -> SyntaxNode<'t> {
                        match self {
                            Self::Leaf(view) => view.syntax(),
                            Self::Pair(view) => view.syntax(),
                        }
                    }
                }
            "#]],
        );
    }

    #[test]
    fn a_role_that_an_accessor_could_not_tell_apart_is_refused() {
        for (rules, expected) in [
            (
                "node A = x:B Lt x:C\nnode B\nnode C",
                "line 6: the role x is for a B and for a C",
            ),
            (
                "node A = x:B y:B\nnode B",
                "line 6: nothing keeps the roles x and y apart",
            ),
            (
                "node A = x:B '<'? y:B\nnode B",
                "line 6: nothing keeps the roles x and y apart",
            ),
            (
                "node A = (x:B '<')? y:B\nnode B",
                "line 6: nothing keeps the roles x and y apart",
            ),
            (
                "node A = '<'? x:B '<' y:B\nnode B",
                "line 6: nothing keeps the roles x and y apart",
            ),
            (
                "node A = x:B '<' y:B '<' x:B\nnode B",
                "line 6: nothing keeps the roles x and y apart",
            ),
            (
                "node A = x:B | y:B\nnode B",
                "line 6: nothing keeps the roles x and y apart",
            ),
            (
                "node A = x:Name Name",
                "line 6: a token of the role x is also there without the role",
            ),
            (
                "node A = type:Name",
                "line 6: the role type needs another name",
            ),
            (
                "node A = bs:B '<' B*\nnode B",
                "line 6: the role bs needs another name",
            ),
            (
                "node A = syntax:Name",
                "line 6: the role syntax needs another name",
            ),
        ] {
            let text = format!(
                "token Lt '<'\ntoken Name\n\ncontextual OfKw 'of'\nnode Root = Name\n{rules}\n"
            );
            assert_eq!(
                generate(&root().unwrap(), &text).unwrap_err(),
                format!("crates/ferrocup_java_syntax/java.grammar: {expected}"),
                "{rules}"
            );
        }
    }

    #[test]
    fn a_wrong_description_names_the_file_and_the_line() {
        assert_eq!(
            generate(&root().unwrap(), "token A\ntoken A\n").unwrap_err(),
            "crates/ferrocup_java_syntax/java.grammar: line 2: the name A is declared twice"
        );
    }

    #[test]
    fn a_file_that_differs_or_is_missing_is_out_of_date() {
        let files = [
            ("same", "a\n".to_owned()),
            ("differs", "a\n".to_owned()),
            ("missing", "a\n".to_owned()),
        ];
        let stale = out_of_date(&files, |path| match path {
            "same" => Ok(b"a\n".to_vec()),
            "differs" => Ok(b"a\r\n".to_vec()),
            _ => Err(io::ErrorKind::NotFound.into()),
        });
        assert_eq!(stale.unwrap(), ["differs", "missing"]);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_an_error() {
        let files = [("secret", String::new())];
        assert!(out_of_date(&files, |_| Err(io::ErrorKind::PermissionDenied.into())).is_err());
    }
}
