class BlockTags {
  /// Text.
  /// @param a the first one,
  ///     on two lines
  /// @param bb another one with a long text that does not fit on one line, so that it is broken here
  /// @return something
  /// @throws IllegalStateException
  ///   never
  /// @see String#length()
  int a(int a, int bb) {
    return 1;
  }

  /// @param b - an item that is long enough to be broken, because it does not fit on this line
  /// @since 1
  /// @deprecated
  void c(int b) {}

  /// @return something
  ///
  ///   with a second
  ///   paragraph
  int d() {
    return 1;
  }
}
