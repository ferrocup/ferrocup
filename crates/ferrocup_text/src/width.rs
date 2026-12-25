//! The width of text that is about to be written.

/// The width of `text` as the length of a line of formatted code is counted: in Unicode code
/// points. A tab counts as one, and so does a wide character or a combining mark.
///
/// It is not the unit of any column. Code that asks for it takes whatever unit is counted here.
pub fn text_width(text: &str) -> usize {
    text.chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_code_point_counts_as_one() {
        assert_eq!(text_width(""), 0);
        assert_eq!(text_width("int a;"), 6);
        assert_eq!(text_width("\t"), 1);
        assert_eq!(text_width("中"), 1);
        // Outside the Basic Multilingual Plane, so two UTF-16 code units.
        assert_eq!(text_width("😀"), 1);
        // An `e` and a combining acute accent.
        assert_eq!(text_width("e\u{301}"), 2);
    }
}
