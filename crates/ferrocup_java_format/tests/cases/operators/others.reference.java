class Others {
  int a = -b, c = - -d + - ++e - ~f - + !g - -1;
  boolean a = !b, c = !!d, e = !(f), g = -(h), i = ~-j, k = -(int) l;
  int a = b ? c : d ? e : f;
  int a =
      aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
          ? bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
          : cccccccccccccccc ? ddddddddddddddddddddd : eeeeeeeeeeeeeeeeeeeeeeeeeeeee;
  int a =
      aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
              && bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
          ? ccccccccccccccc
          : d;
  int a = (int) b + (A & B) (c);
  int a =
      (Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)
          bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb;
  int a =
      (Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa & Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
              & Ccccccccccccccccccccccccc)
          b;
  boolean a = b instanceof C && d instanceof final E e;
  boolean a =
      aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
          instanceof Bbbbbbbbbbbbbbbbb;
  boolean a =
      b
          instanceof
          Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb<
              Ccccccccccccccccccccccccccc, Ddddddddddddddddddddddddddd>;

  void assignments() {
    a = b;
    a = b += c >>= d >>>= e;
    a =
        switch (a) {
          default -> 3;
        };
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa >>>=
        bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb;
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
        bbbbbbbbbbbbbbbbbbbbbbbbbbb = cccccccccccccccccccccccccccccccc;
    for (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb + ccccccccccccccccccccccccccc;
        ;
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb + ccccccccccccccccccccccccccc) {}
    for (;
        ;
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
                bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb + ccccccccccccccccccccccccccc,
            b = c) {}
    for (aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
                bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb + ccccccccccccccccccccccccccc,
            b = c;
        ;
        b = c,
            aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
                bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb + ccccccccccccccccccccccccccc,
            b = c, d = e) {}
  }
}
