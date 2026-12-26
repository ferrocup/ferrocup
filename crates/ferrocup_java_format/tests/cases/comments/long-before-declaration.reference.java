@A
/* a
 * b */ package p;

import a.B;

/* c
 * d */ class LongBeforeDeclaration extends B {
  int a;
  /* e
   * f */ int b;

  void c() {}

  /* g
   * h */ void d() {}
}
