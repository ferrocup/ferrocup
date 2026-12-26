class CommentAmongShortOperands {
  void a() {
    a =
        b
            + // c
            d;
    a =
        aaaaaaaaa
            + /* b */ bbbbbbbbb
            + ccccccccc
            + ddddddddd
            + eeeeeeeee
            + fffffffff
            + ggggggggg
            + hhhhhhhhh
            + i;
  }
}
