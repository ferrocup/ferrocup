class Comments {
  void comments() {
    int[] a = { // c
      1, 2
    };
    int[] a = {
      1, // c
      2
    };
    int[] a = {
      1, 2 // c
    };
    int[] a = {1, /* c */ 2 /* d */};
    int[] a = {
      // c
      1, 2
    };
    int[] a = {
      1,
      // c
      2
    };
    int[] a = {
      1, 2,
      // c
    };
    int[] a = { // c
    };
    int[] a = {
      /* c */
    };
    int[] a = {
      /* c */
    };
    int[] a = {
      1, 2, // c
    };
    int[] a = {
      1, 2, // c
      3, 4
    };
    int[] a = {
      1, 2,
      // c
      3, 4
    };
    int[] a = {
      1, /* c */ 2,
      3, 4,
    };
    foo(
        "a", b, // c
        "c", d);
  }

  @V({
    // c
    1,
    2,
    3
  })
  int b;

  @V({
    // comment here
    1,
    2,
    3
  })
  int b;

  @V({
    // c
    "a"
  })
  int b;

  @V({ // comment here
    1, 2, 3
  })
  int b;

  @V({
    // c
    1,
    "b"
  })
  int b;

  @V({
    // c
    "b",
    1
  })
  int b;

  @V({
    // cc
    1,
    2
  })
  int b;

  @V({
    // ccc
    1,
    2
  })
  int b;

  @V({
    // ccccc
    1,
    2
  })
  int b;

  int[] a = {
    // comment here
    1, 2
  };
  int[] a = {
    // c
    "a", 2
  };

  void longComment() {
    foo(
        // comment here
        "a",
        "bbbbbbbbbbb",
        cccccccccccccccccccccccccccccccccccccccccccccccccccc,
        dddddddddddddddddddddddddddd);
    foo(
        // comment here
        "a",
        "bbbb",
        c,
        "a",
        "bbbb",
        c,
        "a",
        "bbbb",
        c,
        "a",
        "bbbb",
        c,
        "a",
        "bbbb",
        c,
        "a",
        "bbbb",
        c,
        "a",
        "bbbb",
        c,
        "a",
        "bbbb",
        c);
  }
}
