class Annotations {
  @A({})
  int a;

  @A({1})
  int a;

  @A({b, c})
  int a;

  @A({bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccccccccccccccccccccccccc})
  int a;

  @A({
    bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
    cccccccccccccccccccccccccccccccccccccccc,
    dddddddddddddddddddddddddddddddddddddddd
  })
  int a;

  @A(
      b = {
        bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
        cccccccccccccccccccccccccccccccccccccccc,
        dddddddddddddddddddddddddddddddddddddddd
      })
  int a;

  @A(
      b = {
        bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
        cccccccccccccccccccccccccccccccccccccccc,
        dddddddddddddddddddddddddddddddddddddddd
      },
      c = {1, 2})
  int a;

  @A({1, 2, 3, 4})
  int a;

  @A({
    // c
    1, 2,
    3, 4
  })
  int a;

  @A({
    "a", b,
    "c", d
  })
  int a;

  @A({@B(c = 1), @B(c = 2)})
  int a;

  @A({
    @B(c = 1), @B(c = 2),
  })
  int a;

  @A({
    @B(c = dddddddddddddddddddddddddddddd),
    @B(c = dddddddddddddddddddddddddddddddddddddddd),
    @B(c = eeeeeeeeeeeeeeeeeeeeeeeeeeeeee)
  })
  int a;

  @A({
    1, 2,
  })
  int a;

  @V({
    1, 2, // c
    3
  })
  int a;

  @V({1, 2, /* c */ 3})
  int a;

  @V({ // c
    1, 2, 3
  })
  int a;

  @V({
    1, 2, 3 // c
  })
  int a;

  @V({1, 2, 3 /* c */})
  int a;

  @V({
    1, 2, 3, // c
  })
  int a;

  @V({
    1, 2, 3,
  })
  int a;

  @V({
    1, 2, 3,
    // c
  })
  int a;

  @V({
    111111111, 111111111, 111111111, 111111111, 111111111, 111111111, 111111111, 111111111,
    111111111, 111111111
  })
  int a;

  @V({
    111111111,
    111111111,
    111111111,
    111111111,
    111111111,
    111111111,
    111111111,
    111111111,
    111111111,
    111111111 /* c */
  })
  int a;

  @V({
    1,
    a /* c */ + 2,
    3,
  })
  int a;

  @V({
    1,
    a(/* c */ ),
    2,
    3,
  })
  int a;

  @V({
    1, a // c
    , 2, 3,
  })
  int a;

  @V({
    1,
  })
  int a;

  @V({
    1, 2,
  })
  int a;

  @V({
    @A,
  })
  int a;

  @V({
    "a",
  })
  int a;

  @V(
      a = {
        "a",
      })
  int a;

  @V(
      a = {
        "a",
      },
      b = 1)
  int a;
}
