//! What the tool reads: the list of versions, and Unicode's data files.

/// The largest code point.
const LAST: u32 = 0x10_FFFF;

/// How many code points there are.
pub(crate) const CODE_POINTS: usize = LAST as usize + 1;

/// A Java version, and the Unicode version its names follow.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Version<'a> {
    pub(crate) java: u8,
    pub(crate) unicode: &'a str,
}

/// What a code point may be in a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Class {
    None,
    Start,
    Part,
    Ignorable,
}

/// Reads the list of versions, `versions.txt`, whose first lines describe it.
pub(crate) fn versions(text: &str) -> Result<Vec<Version<'_>>, String> {
    let mut versions: Vec<Version<'_>> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let wrong = |what: &str| format!("line {}: {what}", index + 1);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let ["java", java, unicode, page] = line.split(' ').collect::<Vec<_>>()[..] else {
            return Err(wrong("a line is `java <version> <Unicode version> <page>`"));
        };
        let java = java
            .parse()
            .map_err(|_| wrong("the Java version is not a number"))?;
        if versions
            .last()
            .is_some_and(|last| last.java.checked_add(1) != Some(java))
        {
            return Err(wrong("the Java versions do not follow each other"));
        }
        if !is_unicode_version(unicode) {
            return Err(wrong("a Unicode version is three numbers, such as 17.0.0"));
        }
        if !page.starts_with("https://") {
            return Err(wrong("the page is not an address"));
        }
        versions.push(Version { java, unicode });
    }
    if versions.is_empty() {
        return Err("it names no version".to_owned());
    }
    Ok(versions)
}

/// Whether `text` is three numbers with a point between them, as in the name of the folder that
/// Unicode keeps a version in.
pub(crate) fn is_unicode_version(text: &str) -> bool {
    let numbers: Vec<_> = text.split('.').collect();
    let is_number =
        |text: &&str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    numbers.len() == 3 && numbers.iter().all(is_number)
}

/// The class of every code point, from the text of a `UnicodeData.txt`.
pub(crate) fn classes(text: &str) -> Result<Vec<Class>, String> {
    let mut classes = vec![Class::None; CODE_POINTS];
    for (first, last, category) in categories(text)? {
        if let Some(class) = of_category(category)
            && let Some(range) = classes.get_mut(first as usize..=last as usize)
        {
            range.fill(class);
        }
    }
    for (code_point, class) in (0..).zip(&mut classes) {
        if is_ignorable_control(code_point) {
            *class = Class::Ignorable;
        }
    }
    Ok(classes)
}

/// The code points whose category is one of punctuation or of symbols, from the text of a
/// `UnicodeData.txt`: the first and the last of each range, in order.
pub(crate) fn punctuation(text: &str) -> Result<Vec<(u32, u32)>, String> {
    let mut ranges: Vec<(u32, u32)> = Vec::new();
    for (first, last, category) in categories(text)? {
        if !category.starts_with(['P', 'S']) {
            continue;
        }
        match ranges.last_mut() {
            Some((_, end)) if *end + 1 == first => *end = last,
            _ => ranges.push((first, last)),
        }
    }
    Ok(ranges)
}

/// The first and the last code point of each range, and their category, from the text of a
/// `UnicodeData.txt`.
///
/// Its format is in section 5.7.1 of Unicode Standard Annex 44. Each line is one code point, or one
/// end of a range of them, and the third field is its general category. A code point with no line is
/// not assigned.
fn categories(text: &str) -> Result<Vec<(u32, u32, &str)>, String> {
    let mut categories = Vec::new();
    let mut next = 0;
    let mut range: Option<(u32, &str)> = None;
    for (index, line) in text.lines().enumerate() {
        let wrong = |what: &str| format!("line {}: {what}", index + 1);
        let mut fields = line.split(';');
        let (Some(code_point), Some(name), Some(category)) =
            (fields.next(), fields.next(), fields.next())
        else {
            return Err(wrong("there are fewer than three fields"));
        };
        let code_point = u32::from_str_radix(code_point, 16)
            .ok()
            .filter(|&code_point| code_point <= LAST)
            .ok_or_else(|| wrong("the first field is not a code point"))?;
        if code_point < next {
            return Err(wrong("the code points are not in order"));
        }
        next = code_point + 1;
        let first = match range.take() {
            None if name.ends_with(", First>") => {
                range = Some((code_point, category));
                continue;
            }
            None if name.ends_with(", Last>") => {
                return Err(wrong("a range ends that has not started"));
            }
            None => code_point,
            Some((first, of_first)) if name.ends_with(", Last>") && of_first == category => first,
            Some(_) => return Err(wrong("the range on the line before does not end here")),
        };
        if of_category(category).is_none() {
            return Err(wrong("the category is not known"));
        }
        categories.push((first, code_point, category));
    }
    if range.is_some() {
        return Err("the last range does not end".to_owned());
    }
    if next == 0 {
        return Err("it is empty".to_owned());
    }
    Ok(categories)
}

/// The class that a general category gives, or `None` when Unicode has no such category.
///
/// The categories are those that the documentation of `isJavaIdentifierStart`,
/// `isJavaIdentifierPart` and `isIdentifierIgnorable` of `java.lang.Character` names, which section
/// 3.8 of the Java Language Specification defines a name by.
fn of_category(category: &str) -> Option<Class> {
    match category {
        "Lu" | "Ll" | "Lt" | "Lm" | "Lo" | "Nl" | "Sc" | "Pc" => Some(Class::Start),
        "Nd" | "Mn" | "Mc" => Some(Class::Part),
        "Cf" => Some(Class::Ignorable),
        "Me" | "No" | "Pd" | "Ps" | "Pe" | "Pi" | "Pf" | "Po" | "Sm" | "Sk" | "So" | "Zs"
        | "Zl" | "Zp" | "Cc" | "Cs" | "Co" => Some(Class::None),
        _ => None,
    }
}

/// Whether a code point is one of the control characters that a name ignores.
fn is_ignorable_control(code_point: u32) -> bool {
    matches!(code_point, 0x00..=0x08 | 0x0E..=0x1B | 0x7F..=0x9F)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_of_versions_is_read_and_its_comments_are_not() {
        let text =
            "# A comment\n\njava 8 6.2.0 https://a.example/8\njava 9 8.0.0 https://a.example/9\n";
        let expected =
            [(8, "6.2.0"), (9, "8.0.0")].map(|(java, unicode)| Version { java, unicode });
        assert_eq!(versions(text).unwrap(), expected);
    }

    #[test]
    fn a_wrong_list_of_versions_is_refused_with_the_line() {
        for (text, error) in [
            ("", "it names no version"),
            (
                "\njava 8 6.2.0\n",
                "line 2: a line is `java <version> <Unicode version> <page>`",
            ),
            (
                "java x 6.2.0 https://a",
                "line 1: the Java version is not a number",
            ),
            (
                "java 8 6.2.0 https://a\njava 10 8.0.0 https://a",
                "line 2: the Java versions do not follow each other",
            ),
            (
                "java 8 ../6.2.0 https://a",
                "line 1: a Unicode version is three numbers, such as 17.0.0",
            ),
            (
                "java 8 6.2.0 http://a",
                "line 1: the page is not an address",
            ),
        ] {
            assert_eq!(versions(text).unwrap_err(), error, "{text:?}");
        }
    }

    #[test]
    fn a_unicode_version_is_three_numbers() {
        assert!(is_unicode_version("17.0.0"));
        for text in ["", "17", "17.0", "17.0.0.0", "17..0", "17.0.x", "../../.."] {
            assert!(!is_unicode_version(text), "{text:?}");
        }
    }

    #[test]
    fn a_code_point_gets_the_class_of_its_category() {
        let text = "\
0009;<control>;Cc;0;S;;;;;N;;;;;
0024;DOLLAR SIGN;Sc;0;ET;;;;;N;;;;;
0030;DIGIT ZERO;Nd;0;EN;;0;0;0;N;;;;;
0041;LATIN CAPITAL LETTER A;Lu;0;L;;;;;N;;;;0061;
00AD;SOFT HYPHEN;Cf;0;BN;;;;;N;;;;;
3400;<CJK Ideograph Extension A, First>;Lo;0;L;;;;;N;;;;;
4DB5;<CJK Ideograph Extension A, Last>;Lo;0;L;;;;;N;;;;;
D800;<Non Private Use High Surrogate, First>;Cs;0;L;;;;;N;;;;;
DB7F;<Non Private Use High Surrogate, Last>;Cs;0;L;;;;;N;;;;;
";
        let classes = classes(text).unwrap();
        assert_eq!(classes.len(), CODE_POINTS);
        for (code_point, class) in [
            (0x00, Class::Ignorable),
            (0x08, Class::Ignorable),
            (0x09, Class::None),
            (0x0D, Class::None),
            (0x0E, Class::Ignorable),
            (0x1B, Class::Ignorable),
            (0x1C, Class::None),
            (0x24, Class::Start),
            (0x30, Class::Part),
            (0x31, Class::None),
            (0x41, Class::Start),
            (0x7E, Class::None),
            (0x7F, Class::Ignorable),
            (0x9F, Class::Ignorable),
            (0xA0, Class::None),
            (0xAD, Class::Ignorable),
            (0x33FF, Class::None),
            (0x3400, Class::Start),
            (0x4000, Class::Start),
            (0x4DB5, Class::Start),
            (0x4DB6, Class::None),
            (0xD900, Class::None),
        ] {
            assert_eq!(classes[code_point], class, "U+{code_point:04X}");
        }
    }

    #[test]
    fn punctuation_and_symbols_side_by_side_are_one_range() {
        let text = "\
0020;SPACE;Zs;0;WS;;;;;N;;;;;
0021;EXCLAMATION MARK;Po;0;ON;;;;;N;;;;;
0024;DOLLAR SIGN;Sc;0;ET;;;;;N;;;;;
0025;PERCENT SIGN;Po;0;ET;;;;;N;;;;;
0030;DIGIT ZERO;Nd;0;EN;;0;0;0;N;;;;;
005F;LOW LINE;Pc;0;ON;;;;;N;SPACING UNDERSCORE;;;;
D800;<Non Private Use High Surrogate, First>;Cs;0;L;;;;;N;;;;;
DB7F;<Non Private Use High Surrogate, Last>;Cs;0;L;;;;;N;;;;;
";
        let expected = vec![(0x21, 0x21), (0x24, 0x25), (0x5F, 0x5F)];
        assert_eq!(punctuation(text).unwrap(), expected);
    }

    #[test]
    fn a_wrong_data_file_is_refused_with_the_line() {
        for (text, error) in [
            ("", "it is empty"),
            ("0041;A", "line 1: there are fewer than three fields"),
            ("xyz;A;Lu", "line 1: the first field is not a code point"),
            ("110000;A;Lu", "line 1: the first field is not a code point"),
            (
                "0042;B;Lu\n0041;A;Lu",
                "line 2: the code points are not in order",
            ),
            ("0041;A;Xx", "line 1: the category is not known"),
            (
                "0041;<A, Last>;Lu",
                "line 1: a range ends that has not started",
            ),
            (
                "0041;<A, First>;Lu\n0042;B;Lu",
                "line 2: the range on the line before does not end here",
            ),
            (
                "0041;<A, First>;Lu\n0042;<A, Last>;Lo",
                "line 2: the range on the line before does not end here",
            ),
            ("0041;<A, First>;Lu", "the last range does not end"),
        ] {
            assert_eq!(classes(text).unwrap_err(), error, "{text:?}");
        }
    }
}
