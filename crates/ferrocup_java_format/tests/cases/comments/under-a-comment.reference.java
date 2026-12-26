class UnderAComment {
  int a =
      1 // one
          // two
          + 2;

  void b() {
    c(); // one
    // two
    d();
  }
}
