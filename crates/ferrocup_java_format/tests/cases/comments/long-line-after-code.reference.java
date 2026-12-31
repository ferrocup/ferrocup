class A {
  @Abc.Def // a comment that is so long that it does not fit on any line, wherever the name before
  // it is broken
  void a() {
    abc.def(); // a comment that is so long that it does not fit on any line, wherever the code
    // before it is broken
    abc =
        def; // a comment that is so long that it does not fit on any line, wherever the code before
    // it is broken
  }
}
