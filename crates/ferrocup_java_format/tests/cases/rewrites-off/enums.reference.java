enum A {
  B,
  C
}

enum D {
  E,
  F,
}

enum G {
  H,
  I;
}

enum J {
  K,
  L,
  ;
}

enum M {
  ;
}

enum N {
  ;
  int a;
}

enum O {
  P(1, 2),
  Q {
    int a;
  },
  R(3) {},

  S,

  T;

  int a;
  int b;

  void c() {}
}

enum U { // a
  V, // b
  // c
  W, /* d */
  X /* e */,
  Y // f
  // g
}

enum Z {
  AA /* a */; /* b */
  int c;
}

enum BB {
  CC, // a
  ; // b
  // c
}

enum DD {
  /** a */
  EE,
  /** b */
  FF;
  ;
  ;
  int c;
}

enum LL {
  MM; // a

  // b

  int c;
}

enum NN {
  // a
  ;
}
