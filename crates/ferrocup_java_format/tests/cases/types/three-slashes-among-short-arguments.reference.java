enum A {
  B(
      1,
      2,
      /// a comment that is as long as a line can be, so that it does not fit after the two values
      3);
  int[] c = {
    1,
    2,
    /// another one that is as long as a line can be, which does not fit there either
    3
  };
}

class D {
  int[] e = {
    1, 2, 3
    /// f
    , 4
  };

  void g() {
    h(
        1, 2, 3
        /// i
        , 4);
  }
}
