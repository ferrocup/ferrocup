class CommentBeforeACondition {
  void a() {
    if (b) {
      c();
    } else /* d */ if (e) {
      f();
    }
    if (b) c();
    else /* d */ if (e) f();
    else g();
    assert /* h */ i;
    assert /* h */ i : /* j */ "k";
  }
}
