class A {
  @Abcdefghijkl./* a */ Bcdefghijklm
  void a() {}

  @Abcdefghijkl./* a */ Bcdefghijklm(1)
  void b() {}

  @Abcdefghijkl // a
      .Bcdefghijklm
  void c() {}

  @Abcdefghijkl // a
          .Bcdefghijklm(
      1)
  void d() {}

  @Abcdefghijkl /* a */.Bcdefghijklm(b = 1)
  void e() {}

  @Abcdefghijkl.Bcdefghijklm /* a */(1)
  void f() {}

  @Abcdefghijkl.Bcdefghijklm // a
      (
      1)
  void g() {}

  @Abcdefghijkl.Bcdefghijklm /* a */(1)
  void h() {}

  @Abcdefghijkl.Bcdefghijklm /* a */(b = 1)
  void i() {}

  @Abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz.
      /* a */ Abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz
  void j() {}

  @Abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz /* a */
      .Abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz
  void k() {}

  @Abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz
          .Abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz /* a */(
      1)
  void l() {}

  @Abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz
      .Abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz /* a */(b = 1)
  void m() {}

  @Abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz
          .Abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz // a
      (
      1)
  void n() {}
}
