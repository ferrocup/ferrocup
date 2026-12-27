class Blocks {
  /// Text.
  ///
  /// # A heading
  ///
  /// Text right after it.
  ///
  /// ## Another one ##
  int a;

  /// Text.
  ///
  /// - an item that goes on
  /// - another item with a long text that does not fit on one line, so that it is broken as a text
  ///   is
  ///   - one in it
  /// - the last
  ///
  /// 1. first
  /// 2. second
  int b;

  /// Text.
  ///
  /// > A quote of two lines
  int c;

  /// Text.
  ///
  /// Some code:
  ///
  /// ```java
  ///   int   a;
  ///
  ///   int b;
  /// ```
  ///
  /// More text.
  int d;

  /// Text.
  ///
  ///     indented  code
  ///       and more
  ///
  /// More.
  int e;

  /// Text.
  ///
  /// | a | b   |
  /// |---|-----|
  /// | c | d e |
  int f;
}
