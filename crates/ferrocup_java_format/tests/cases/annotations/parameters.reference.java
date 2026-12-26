record A(@B int a, @B @C(1) int b) {
  void c(@B int d, @B final int e, final @B int f, @B(1) int g) {}

  void h(
      @Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb @Ccccccccccccccccccccccccccccccc
          int iiiiiiiii) {}

  void h(
      @Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
          @Ccccccccccccccccccccccccccccccccccccccc
          int i) {}

  void h(
      @Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(1)
          final Cccccccccccccccccccccccccccccccc ddddddddd) {}
}
