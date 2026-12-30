class ArgumentNameWrapped {
  private ttttttttttttttttttttttttttttttttttttttttttttttttttttt
      /* n= */ vvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvv;

  void f(
      ttttttttttttttttttttttttttttttttttttttttttttttttttttt
          /* n= */ vvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvv,
      int b) {}

  void g(A a, B b) {
    g(/* €= */ a, /* a‿b= */ b);
    g(/*a² =*/ a, b);
  }
}
