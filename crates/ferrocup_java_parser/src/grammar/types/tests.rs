//! Types on their own, each inside an error node, which may hold anything. What is said of javac was
//! seen by running the javac of each version from 8 to 27 on a field of the type.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "expect-test writes a snapshot like this"
)]

use std::fmt::Write as _;

use expect_test::{Expect, expect};
use ferrocup_java_syntax::SyntaxElement;

use super::*;
use crate::parser::tests::run_at;

/// The shape of what is in a tree: each node as its kind and what it holds, and each token as its
/// text.
fn shape(element: SyntaxElement<'_>) -> String {
    match element {
        SyntaxElement::Token(token) => token.text().to_owned(),
        SyntaxElement::Node(node) => {
            let inside: Vec<_> = node
                .children_with_tokens()
                .filter(|child| !child.kind().is_skipped() && child.kind() != SyntaxKind::Eof)
                .map(shape)
                .collect();
            format!("{:?}({})", node.kind(), inside.join(" "))
        }
    }
}

/// Reads a type at a version, and gives its shape, what is left after it, and the errors.
fn read(text: &str, version: JavaVersion) -> (String, String, Vec<String>) {
    let mut left = String::new();
    let (tree, errors) = run_at(version, text, |parser| {
        let outer = parser.start();
        type_(parser);
        left = text
            .get(parser.range().start().to_usize()..)
            .unwrap()
            .to_owned();
        while !parser.at(SyntaxKind::Eof) {
            parser.bump_any();
        }
        outer.finish(parser, SyntaxKind::Error);
    });
    let outer = tree.root().first_child().unwrap();
    let read = outer
        .children()
        .map(|node| shape(SyntaxElement::Node(node)));
    let read = read.collect::<Vec<_>>().join(" ");
    let errors = errors
        .iter()
        .map(|error| format!("{}: {}", error.range, error.kind))
        .collect();
    (read, left, errors)
}

fn reads(texts: &[&str], expected: &Expect) {
    let mut all = String::new();
    for text in texts {
        let (shape, left, errors) = read(text, JavaVersion::NEWEST);
        writeln!(all, "{text}").unwrap();
        if !shape.is_empty() {
            writeln!(all, "  {shape}").unwrap();
        }
        if !left.is_empty() {
            writeln!(all, "  left: {left}").unwrap();
        }
        for error in errors {
            writeln!(all, "  {error}").unwrap();
        }
    }
    expected.assert_eq(&all);
}

#[test]
fn a_type() {
    reads(
        &[
            "int",
            "void",
            "A",
            "a.b.C",
            "int[]",
            "A[][]",
            "A<B>",
            "A<B, C>[]",
            "A<B<C<D>>>",
            "a.B<C>.D<E>",
            "A<?>",
            "A<? extends B, ? super C[]>",
        ],
        &expect![[r#"
            int
              PrimitiveType(int)
            void
              VoidType(void)
            A
              ClassType(ClassTypePart(A))
            a.b.C
              ClassType(ClassTypePart(a) . ClassTypePart(b) . ClassTypePart(C))
            int[]
              ArrayType(PrimitiveType(int) Dimension([ ]))
            A[][]
              ArrayType(ClassType(ClassTypePart(A)) Dimension([ ]) Dimension([ ]))
            A<B>
              ClassType(ClassTypePart(A TypeArguments(< ClassType(ClassTypePart(B)) >)))
            A<B, C>[]
              ArrayType(ClassType(ClassTypePart(A TypeArguments(< ClassType(ClassTypePart(B)) , ClassType(ClassTypePart(C)) >))) Dimension([ ]))
            A<B<C<D>>>
              ClassType(ClassTypePart(A TypeArguments(< ClassType(ClassTypePart(B TypeArguments(< ClassType(ClassTypePart(C TypeArguments(< ClassType(ClassTypePart(D)) >))) >))) >)))
            a.B<C>.D<E>
              ClassType(ClassTypePart(a) . ClassTypePart(B TypeArguments(< ClassType(ClassTypePart(C)) >)) . ClassTypePart(D TypeArguments(< ClassType(ClassTypePart(E)) >)))
            A<?>
              ClassType(ClassTypePart(A TypeArguments(< Wildcard(?) >)))
            A<? extends B, ? super C[]>
              ClassType(ClassTypePart(A TypeArguments(< Wildcard(? extends ClassType(ClassTypePart(B))) , Wildcard(? super ArrayType(ClassType(ClassTypePart(C)) Dimension([ ]))) >)))
        "#]],
    );
}

#[test]
fn an_annotation_belongs_to_what_is_after_it() {
    reads(
        &[
            "@A int",
            "@A B",
            "a.@B C",
            "@A(b) @C D @E [] @F(@G) []",
            "A<@B C, @D ? extends @E F>",
        ],
        &expect![[r#"
            @A int
              PrimitiveType(Annotation(@ Name(A)) int)
            @A B
              ClassType(ClassTypePart(Annotation(@ Name(A)) B))
            a.@B C
              ClassType(ClassTypePart(a) . ClassTypePart(Annotation(@ Name(B)) C))
            @A(b) @C D @E [] @F(@G) []
              ArrayType(ClassType(ClassTypePart(Annotation(@ Name(A) AnnotationArguments(( NameExpr(b) ))) Annotation(@ Name(C)) D)) Dimension(Annotation(@ Name(E)) [ ]) Dimension(Annotation(@ Name(F) AnnotationArguments(( Annotation(@ Name(G)) ))) [ ]))
            A<@B C, @D ? extends @E F>
              ClassType(ClassTypePart(A TypeArguments(< ClassType(ClassTypePart(Annotation(@ Name(B)) C)) , Wildcard(Annotation(@ Name(D)) ? extends ClassType(ClassTypePart(Annotation(@ Name(E)) F))) >)))
        "#]],
    );
}

#[test]
fn what_javac_reads_as_a_type_and_java_does_not_have() {
    reads(
        &[
            "A<int>",
            "A<void>",
            "A<? extends int>",
            "int.A",
            "A<B[].C<D>[]>",
            "int.@A B c",
            "A[]<B>[].C d",
        ],
        &expect![[r#"
            A<int>
              ClassType(ClassTypePart(A TypeArguments(< PrimitiveType(int) >)))
            A<void>
              ClassType(ClassTypePart(A TypeArguments(< VoidType(void) >)))
            A<? extends int>
              ClassType(ClassTypePart(A TypeArguments(< Wildcard(? extends PrimitiveType(int)) >)))
            int.A
              PrimitiveType(int) Error(. A)
              3..4: only a class or an interface has member types
            A<B[].C<D>[]>
              ClassType(ClassTypePart(A TypeArguments(< ArrayType(ClassType(ClassTypePart(B)) Dimension([ ])) Error(. C TypeArguments(< ClassType(ClassTypePart(D)) >) Dimension([ ])) >)))
              5..6: only a class or an interface has member types
            int.@A B c
              PrimitiveType(int) Error(. Annotation(@ Name(A)) B)
              left: c
              3..4: only a class or an interface has member types
            A[]<B>[].C d
              ArrayType(ClassType(ClassTypePart(A)) Dimension([ ])) Error(TypeArguments(< ClassType(ClassTypePart(B)) >) Dimension([ ])) Error(. C)
              left: d
              3..4: an array type has no type arguments
              8..9: only a class or an interface has member types
        "#]],
    );
}

#[test]
fn what_is_no_type() {
    reads(
        &[
            "@A",
            "A.",
            "A.<B>",
            "A.int",
            "void[]",
            "A[",
            "A[1]",
            "A[]]",
            "A<>",
            "A<B",
            "A<B>>",
            "A<B,>",
            "A<,B>",
            "A<B C>",
            "A<1>",
            "A<1 + 2, B>",
            "A<? extends>",
            "A<? extends B & C>",
            "A<super B>",
            "A<;>",
            "A @B c",
            "1",
        ],
        &expect![[r#"
            @A
              ClassType(ClassTypePart(Annotation(@ Name(A))))
              2..2: expected a type
            A.
              ClassType(ClassTypePart(A) .)
              2..2: expected a type
            A.<B>
              ClassType(ClassTypePart(A) .)
              left: <B>
              2..2: expected a type
            A.int
              ClassType(ClassTypePart(A) .)
              left: int
              2..2: expected a type
            void[]
              VoidType(void)
              left: []
            A[
              ArrayType(ClassType(ClassTypePart(A)) Dimension([))
              2..2: expected `]`
            A[1]
              ArrayType(ClassType(ClassTypePart(A)) Dimension([))
              left: 1]
              2..2: expected `]`
            A[]]
              ArrayType(ClassType(ClassTypePart(A)) Dimension([ ]))
              left: ]
            A<>
              ClassType(ClassTypePart(A TypeArguments(< >)))
              2..2: expected a type
            A<B
              ClassType(ClassTypePart(A TypeArguments(< ClassType(ClassTypePart(B)))))
              3..3: expected `>`
            A<B>>
              ClassType(ClassTypePart(A TypeArguments(< ClassType(ClassTypePart(B)) >)))
              left: >
            A<B,>
              ClassType(ClassTypePart(A TypeArguments(< ClassType(ClassTypePart(B)) , >)))
              4..4: expected a type
            A<,B>
              ClassType(ClassTypePart(A TypeArguments(< , ClassType(ClassTypePart(B)) >)))
              2..2: expected a type
            A<B C>
              ClassType(ClassTypePart(A TypeArguments(< ClassType(ClassTypePart(B)) ClassType(ClassTypePart(C)) >)))
              3..3: expected `,`
            A<1>
              ClassType(ClassTypePart(A TypeArguments(< Error(1) >)))
              2..3: expected a type, found a number
            A<1 + 2, B>
              ClassType(ClassTypePart(A TypeArguments(< Error(1 + 2) , ClassType(ClassTypePart(B)) >)))
              2..3: expected a type, found a number
            A<? extends>
              ClassType(ClassTypePart(A TypeArguments(< Wildcard(? extends) >)))
              11..11: expected a type
            A<? extends B & C>
              ClassType(ClassTypePart(A TypeArguments(< Wildcard(? extends ClassType(ClassTypePart(B))) Error(& C) >)))
              14..15: expected `>`, found `&`
            A<super B>
              ClassType(ClassTypePart(A TypeArguments(< Error(super B) >)))
              2..7: expected a type, found `super`
            A<;>
              ClassType(ClassTypePart(A TypeArguments(<)))
              left: ;>
              2..2: expected `>`
            A @B c
              ClassType(ClassTypePart(A))
              left: @B c
            1
              left: 1
        "#]],
    );
}

#[test]
fn what_is_looked_past_in_brackets_is_read_in_them() {
    reads(
        &["A @B(;) []", "A @B(]) []", "A<@B(c }) ?>"],
        &expect![[r#"
            A @B(;) []
              ArrayType(ClassType(ClassTypePart(A)) Dimension(Annotation(@ Name(B) AnnotationArguments(( Error(;) ))) [ ]))
              5..6: expected `)`, found `;`
            A @B(]) []
              ArrayType(ClassType(ClassTypePart(A)) Dimension(Annotation(@ Name(B) AnnotationArguments(( Error(]) ))) [ ]))
              5..6: expected `)`, found `]`
            A<@B(c }) ?>
              ClassType(ClassTypePart(A TypeArguments(< Wildcard(Annotation(@ Name(B) AnnotationArguments(( NameExpr(c) Error(}) ))) ?) >)))
              7..8: expected `)`, found `}`
        "#]],
    );
}

#[test]
fn a_word_names_no_type_from_the_version_that_gave_it_a_meaning() {
    for (word, first) in [
        ("var", JavaVersion::JAVA_10),
        ("yield", JavaVersion::JAVA_14),
        ("record", JavaVersion::JAVA_16),
        ("sealed", JavaVersion::JAVA_17),
        ("permits", JavaVersion::JAVA_17),
    ] {
        for version in JavaVersion::all() {
            let errors = |shape: &str| read(&shape.replace('$', word), version).2;
            for refused in ["$", "$[]", "@A $", "A<$>", "A<? super $[]>", "A<B, @C $>"] {
                let count = usize::from(version >= first);
                assert_eq!(errors(refused).len(), count, "{refused} {word} {version}");
            }
            for accepted in [
                "$<A>",
                "$.A",
                "a.$",
                "A<$<B>>",
                "@$ A",
                "a.$[]",
                "$ @A []",
                "A<$ @A []>",
            ] {
                assert_eq!(errors(accepted), [""; 0], "{accepted} {word} {version}");
            }
        }
    }
    let (_, _, errors) = read("yield", JavaVersion::NEWEST);
    assert_eq!(errors, ["0..5: `yield` cannot be the name of a type"]);
    for word in ["when", "module", "with", "to"] {
        assert_eq!(read(word, JavaVersion::NEWEST).2, [""; 0], "{word}");
    }
}

#[test]
fn an_underscore_names_no_type_from_java_9() {
    for version in JavaVersion::all() {
        for text in ["_", "a._", "A<_>", "@_ A"] {
            let count = usize::from(version >= JavaVersion::JAVA_9);
            assert_eq!(read(text, version).2.len(), count, "{text} {version}");
        }
    }
}
