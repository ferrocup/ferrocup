class Summary {
  /// # A heading
  ///
  /// Text after it. More text.
  int a;

  /// Gives something such as
  ///
  /// ```
  /// code
  /// ```
  ///
  /// More text.
  int b;

  /// Gives the text of a parameter, which is broken where this line is too long, as here _emphasis_
  /// is.
  int c;

  /// Gives a text _with emphasis_ in it.
  int d;

  /// See [the U.S. law](https://example.com/a) for a list that is not empty and **all** the details
  /// of it.
  ///
  /// # A heading
  ///
  /// Text.
  ///
  /// ## Another one
  int e;

  /// Closes it (see `close()`). It waits until _all_ of `it` is done.
  ///
  /// More.
  int f;

  ///
  ///     code
  ///
  /// Text
  /// after it.
  int g;

  /// {@inheritDoc}
  ///
  /// Text after it.
  ///
  /// ```
  /// code
  /// ```
  int h;

  /// 1. one
  /// 2. two
  ///
  ///    {@snippet :
  ///   code
  /// }
  ///
  ///    Not a heading ===
  int i;
}
