//! What the page gets for a Java text and the text of a `ferrocup.toml`.

use expect_test::{Expect, expect};
use ferrocup_wasm::{Kind, first_configuration, format, version};

fn check(java: &str, more: &str, kind: Kind, text: &Expect) {
    let configuration = first_configuration() + more;
    let answer = format(java.to_owned(), configuration);
    assert_eq!(answer.kind(), kind);
    text.assert_eq(&answer.text());
}

#[test]
fn a_text_is_formatted_whole() {
    check(
        "class A{int a=1;String s=\"\u{fc}\u{1f980}\";}",
        "",
        Kind::Formatted,
        &expect![[r#"
            class A {
              int a = 1;
              String s = "ü🦀";
            }
        "#]],
    );
}

#[test]
fn a_formatted_text_and_an_empty_one_stay_as_they_are() {
    check(
        "class A {}\n",
        "",
        Kind::Formatted,
        &expect![[r"
        class A {}
    "]],
    );
    check("", "", Kind::Formatted, &expect![[r""]]);
}

#[test]
fn an_option_of_the_configuration_applies() {
    check(
        "class A{int a;}",
        "[formatter]\nindent-width = 8\n",
        Kind::Formatted,
        &expect![[r"
            class A {
                    int a;
            }
        "]],
    );
}

#[test]
fn a_syntax_error_is_reported_with_its_line() {
    check(
        "class A {\n  int = 1;\n}\n",
        "",
        Kind::Reported,
        &expect![[r"
            Playground.java:2:6: error: expected a name
              |
            2 |   int = 1;
              |      ^
        "]],
    );
}

#[test]
fn a_byte_order_mark_is_refused_in_either_text() {
    check(
        "\u{feff}class A {}\n",
        "",
        Kind::Reported,
        &expect![[r"
        Playground.java: error: this file starts with a byte-order mark
          = help: save it as UTF-8 without a byte-order mark
    "]],
    );
    let answer = format(
        "class A {}\n".to_owned(),
        "\u{feff}".to_owned() + &first_configuration(),
    );
    assert_eq!(answer.kind(), Kind::Reported);
    expect![[r"
        ferrocup.toml: error: this file starts with a byte-order mark
          = help: save it as UTF-8 without a byte-order mark
    "]]
    .assert_eq(&answer.text());
}

#[test]
fn a_mistake_in_the_configuration_is_reported_in_its_own_text() {
    check(
        "class A{}",
        "[formatter]\nindent-widht = 4\n",
        Kind::Reported,
        &expect![[r"
            ferrocup.toml:4:1: error: unknown key `indent-widht` in the table `formatter`
              |
            4 | indent-widht = 4
              | ^^^^^^^^^^^^
              = help: the closest known key is `indent-width`
        "]],
    );
}

#[test]
fn another_version_of_ferrocup_is_an_error() {
    let configuration = first_configuration().replace(&version(), "999.0.0");
    let answer = format("class A{}".to_owned(), configuration);
    assert_eq!(answer.kind(), Kind::Reported);
    expect![[r#"
        ferrocup.toml:2:20: error: this file is for Ferrocup `999.0.0`, and this is Ferrocup 0.0.1
          |
        2 | ferrocup-version = "999.0.0"
          |                    ^^^^^^^^^
          = help: run Ferrocup `999.0.0`, or change the line to `ferrocup-version = "0.0.1"`
    "#]]
    .assert_eq(&answer.text());
}

#[test]
fn a_file_that_the_configuration_excludes_is_left_out() {
    check(
        "class A{}",
        "exclude = [\"Playground.java\"]\n",
        Kind::LeftOut,
        &expect![[r""]],
    );
}
