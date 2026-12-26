package p;

enum Enums {
  /** @deprecated */ A() { ; public int a() { return 1; } }, B, ; ;
  ;
  public int a() { return 2; };
  /** @deprecated */ ;
  int b;
  enum C { ; }
  enum D { ; ; }
  enum E { F; ; }
  enum L { M { ; int n; ; } }
  enum G { /** @deprecated */ ; int h; }
  enum I { J }
  @interface K { int l(); ; }
}
