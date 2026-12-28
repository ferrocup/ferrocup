class CommentBeforeAnIndex {
  void a() {
    b // c
            [1] =
        2;
    b // c
            [1] // d
            [2] =
        3;
    b[1] // c
            [2] =
        3;
    b.e // c
            [1] =
        2;
    f =
        b // c
            [1];
  }
}
