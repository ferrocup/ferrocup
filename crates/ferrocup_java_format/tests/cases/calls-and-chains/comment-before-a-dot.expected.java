class CommentBeforeADot {
  void a() {
    a
        // b
        .c() /* d */
        .e()
        .f();
  }
}
