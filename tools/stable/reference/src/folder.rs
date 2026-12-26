//! The options of a folder of cases, and the flags of the reference formatter that match them.

use ferrocup_config::{FERROCUP_VERSION, FormatterSettings, LineEnding, read};
use ferrocup_text::SourceText;

/// The options that a folder's `ferrocup.toml` sets.
///
/// The file does not name a version of Ferrocup, which it would have to follow at each release.
pub(crate) fn settings(text: &str) -> Result<FormatterSettings, String> {
    let text = format!("ferrocup-version = \"{FERROCUP_VERSION}\"\n{text}");
    let text = SourceText::from_string(text).map_err(|error| error.to_string())?;
    let file = read(&text);
    if let Some(problem) = file.problems().first() {
        return Err(problem.to_diagnostic().message().to_owned());
    }
    let settings = file.settings().ok_or("it gives no settings")?;
    Ok(settings.formatter().clone())
}

/// The flags with which the reference formatter does what the options say, or `None` when it has
/// none for one of them.
///
/// The rewrites that the guide asks for and the text of the markers are not looked at. The formatter
/// has neither, and a case where that shows is a departure. Nor is the folder's Java version: the
/// formatter reads each file as the newest Java.
pub(crate) fn flags(settings: &FormatterSettings) -> Option<Vec<String>> {
    // A new option does not compile until it is looked at here.
    let &FormatterSettings {
        indent_width,
        line_width,
        line_ending,
        sort_imports,
        remove_unused_imports,
        reorder_modifiers,
        reflow_strings,
        format_doc_comments,
        remove_redundant_semicolons,
        remove_empty_annotation_parentheses,
        remove_lambda_parameter_parentheses,
        sort_module_directives: _,
        add_braces: _,
        uppercase_long_suffix: _,
        sort_doc_tags: _,
        off_marker: _,
        on_marker: _,
    } = settings;
    if line_ending != LineEnding::Lf {
        return None;
    }
    let mut flags = vec![format!("--max-line-length={line_width}")];
    match indent_width {
        2 => {}
        // It has another order for imports then.
        4 if !sort_imports => flags.push("--aosp".to_owned()),
        _ => return None,
    }
    for (is_on, flag) in [
        (sort_imports, "--skip-sorting-imports"),
        (remove_unused_imports, "--skip-removing-unused-imports"),
        (reorder_modifiers, "--skip-reordering-modifiers"),
        (reflow_strings, "--skip-reflowing-long-strings"),
        (format_doc_comments, "--skip-javadoc-formatting"),
    ] {
        if !is_on {
            flags.push(flag.to_owned());
        }
    }
    // One flag turns off all three.
    match (
        remove_redundant_semicolons,
        remove_empty_annotation_parentheses,
        remove_lambda_parameter_parentheses,
    ) {
        (true, true, true) => {}
        (false, false, false) => flags.push("--cleanup=false".to_owned()),
        _ => return None,
    }
    Some(flags)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flags_of(options: &str) -> Option<String> {
        let text = format!("java-version = 27\n[formatter]\n{options}");
        Some(flags(&settings(&text).unwrap())?.join(" "))
    }

    #[test]
    fn an_option_has_its_flag() {
        for (options, flags) in [
            ("", "--max-line-length=100"),
            ("line-width = 80", "--max-line-length=80"),
            (
                "indent-width = 4\nsort-imports = false",
                "--max-line-length=100 --aosp --skip-sorting-imports",
            ),
            (
                "remove-unused-imports = false\nreorder-modifiers = false",
                "--max-line-length=100 --skip-removing-unused-imports --skip-reordering-modifiers",
            ),
            (
                "reflow-long-strings = false\nformat-doc-comments = false",
                "--max-line-length=100 --skip-reflowing-long-strings --skip-javadoc-formatting",
            ),
            (
                "remove-redundant-semicolons = false\n\
                 remove-empty-annotation-parentheses = false\n\
                 remove-lambda-parameter-parentheses = false",
                "--max-line-length=100 --cleanup=false",
            ),
            // No flag, and no reason to have no reference file.
            (
                "add-braces = false\noff-marker = \"off\"",
                "--max-line-length=100",
            ),
        ] {
            assert_eq!(flags_of(options).as_deref(), Some(flags), "{options}");
        }
    }

    #[test]
    fn an_option_that_the_formatter_does_not_have_has_none() {
        for options in [
            "line-ending = \"crlf\"",
            "line-ending = \"cr\"",
            "indent-width = 3",
            "indent-width = 4",
            "remove-redundant-semicolons = false",
            "remove-redundant-semicolons = false\nremove-empty-annotation-parentheses = false",
        ] {
            assert_eq!(flags_of(options), None, "{options}");
        }
    }

    #[test]
    fn a_wrong_file_is_an_error() {
        for text in ["", "java-version = 27\nno-such-key = 1", "java-version"] {
            assert!(settings(text).is_err(), "{text}");
        }
    }
}
