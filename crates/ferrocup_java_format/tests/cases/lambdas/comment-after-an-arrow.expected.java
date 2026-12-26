class CommentAfterAnArrow {
  Runnable a =
      () -> // b
          c();

  void a() {
    a.b(
        x -> // c
            d());
    return x -> // c
        d();
  }
}
