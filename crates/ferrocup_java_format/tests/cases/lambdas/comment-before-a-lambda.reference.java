class CommentBeforeALambda {
  void a() {
    b(
        // c
        d -> 1,
        e);
    b(
        // c
        () -> 1, e);
  }
}
