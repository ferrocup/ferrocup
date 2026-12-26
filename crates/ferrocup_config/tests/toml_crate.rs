//! What Ferrocup needs of the parser of the `toml` crate. A new version of the crate that answers
//! another way fails here.

use toml::de::{DeTable, DeValue};

/// Each key and value of a table and of the tables in it, with the text at the place of each.
fn places(text: &str) -> Vec<(String, String)> {
    fn add(text: &str, table: &DeTable<'_>, places: &mut Vec<(String, String)>) {
        for (key, value) in table {
            let at = |span| text.get(span).unwrap_or("not a place").to_owned();
            places.push((at(key.span()), at(value.span())));
            if let DeValue::Table(inner) = value.get_ref() {
                add(text, inner, places);
            }
        }
    }
    let (table, mistakes) = DeTable::parse_recoverable(text);
    assert_eq!(mistakes, []);
    let mut places = Vec::new();
    add(text, table.get_ref(), &mut places);
    places
}

#[test]
fn every_key_and_value_has_its_place() {
    let text =
        "a = 1_7\n\"b\" = [\"é\", 0x11]\nc.d = 'x' # why\n[e]\nf = { g = 1.5 }\n[[h]]\n[e.i]\n";
    let expected = [
        ("a", "1_7"),
        ("\"b\"", "[\"é\", 0x11]"),
        ("c", "c"),
        ("d", "'x'"),
        ("e", "[e]"),
        ("f", "{ g = 1.5 }"),
        ("g", "1.5"),
        ("i", "[e.i]"),
        ("h", "[[h]]"),
    ];
    let expected = expected.map(|(key, value)| (key.to_owned(), value.to_owned()));
    assert_eq!(places(text), expected);
}

#[test]
fn an_entry_of_a_list_has_its_place() {
    let text = "a = [ \"é\", 'b',\n1 ]";
    let table = DeTable::parse(text).unwrap();
    let list = table.get_ref().iter().next().unwrap().1.get_ref();
    let entries: Vec<_> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| text.get(entry.span()).unwrap())
        .collect();
    assert_eq!(entries, ["\"é\"", "'b'", "1"]);
}

#[test]
fn an_integer_is_given_without_its_separators_and_its_prefix() {
    let integer = |text: &str| {
        let value = DeValue::parse(text).unwrap();
        let integer = value.get_ref().as_integer().unwrap();
        (integer.as_str().to_owned(), integer.radix())
    };
    assert_eq!(integer("1_7"), ("17".to_owned(), 10));
    assert_eq!(integer("+17"), ("+17".to_owned(), 10));
    assert_eq!(integer("-17"), ("-17".to_owned(), 10));
    assert_eq!(integer("0x1_1"), ("11".to_owned(), 16));
    let long = "9".repeat(100);
    assert_eq!(integer(&long), (long, 10));
}

#[test]
fn the_parser_goes_on_after_a_mistake() {
    let text = "a = \nb = 1 2\nc = 3\nc = 4\n[d\n";
    let (_, mistakes) = DeTable::parse_recoverable(text);
    let mut lines: Vec<_> = mistakes
        .iter()
        .map(|mistake| {
            let start = mistake.span().unwrap().start;
            1 + text.get(..start).unwrap().matches('\n').count()
        })
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, [1, 2, 4, 5]);
}

/// TOML 1.1.0 allows a line break and a comma at the end in an inline table, the escapes `\e` and
/// `\x`, and a time without seconds. TOML 1.0.0 allows none of them.
#[test]
fn the_parser_reads_toml_1_1() {
    for text in [
        "a = {\n  b = 1,\n}\n",
        "a = \"\\e[0m\"\n",
        "a = \"\\x41\"\n",
        "a = 07:32\n",
    ] {
        assert_eq!(DeTable::parse_recoverable(text).1, [], "{text:?}");
    }
}

/// TOML has no number that is a radix and no digit, and none where letters follow the digits. The
/// parser gives each of these as a whole number, with no mistake, and the crate reports it in the
/// parser's place.
#[test]
fn what_is_no_number_is_given_as_one() {
    for (text, expected) in [
        ("a = 0x\n", ""),
        ("a = 0o\n", ""),
        ("a = 0b\n", ""),
        ("a = 1_7x\n", "17x"),
        ("a = -9_b\n", "-9b"),
        ("a = 1_0+1\n", "10+1"),
    ] {
        let (table, mistakes) = DeTable::parse_recoverable(text);
        assert_eq!(mistakes, [], "{text:?}");
        let digits: Vec<_> = table
            .get_ref()
            .values()
            .map(|value| match value.get_ref() {
                DeValue::Integer(integer) => integer.as_str().to_owned(),
                other => format!("{other:?}"),
            })
            .collect();
        assert_eq!(digits, [expected], "{text:?}");
    }
}

#[test]
fn deep_nesting_is_a_mistake_and_not_a_crash() {
    for text in [
        format!("a = {}", "[".repeat(200_000)),
        format!("a = {}", "{b=".repeat(200_000)),
        format!("[{}a]", "a.".repeat(200_000)),
        format!("{}a = 1", "a.".repeat(200_000)),
    ] {
        assert_ne!(DeTable::parse_recoverable(&text).1, []);
    }
}
