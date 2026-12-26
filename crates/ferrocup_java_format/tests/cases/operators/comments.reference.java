class Comments {
  void a() {
    a =
        b // c
            + d;
    a =
        bbbbbbbbbb
            + // c
            d;
    a =
        b
            // c
            + d
            // e
            + f;
    a = b + d // c
    ;
    a = // c
        b + d;
    a = /* c */ b /* d */ + /* e */ f;
    a // c
        =
        b + d;
    a =
        b // c
            ? d // e
            : f;
    a =
        b
            ? // c
            d
            : // e
            f;
    a =
        b // c
            instanceof D;
    a =
        b
            instanceof // c
            D;
    a =
        (int) // c
            b;
    a =
        ( // c
        b);
    a = (/* c */ b /* d */);
    a =
        ( // c
        b + d);
    a =
        ( // c
        b ? d : e);
    a =
        ( // c
        b instanceof D);
    a =
        ( // c
        b = d);
    a =
        ( // c
        (int) b);
    a = b < /* c */ d;
    a =
        (b // c
        );
    a =
        - // c
        b;
  }
}
