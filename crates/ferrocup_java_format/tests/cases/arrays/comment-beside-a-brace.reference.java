class CommentBesideABrace {
  int[] a = {
    /* b */
    1, 2
  };

  int[] a = {1, 2
    // b
  };

  int[] a = {1, 2
    /* b */
  };

  int[] a = {1, 2 /* b */,};

  @A({
    /* b */
    1,
    2
  })
  int a;
}
