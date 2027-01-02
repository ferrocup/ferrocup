enum E {
  A,
  B(1)

  ,
  C
}

enum F {
  A(1) {
    int a;
  }

  , B
}

enum G {
  @X A(1)

  ,
  B,
  // c
  C(1)

  ,
  D
}
