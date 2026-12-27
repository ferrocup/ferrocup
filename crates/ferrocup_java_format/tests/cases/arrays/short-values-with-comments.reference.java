class ShortValuesWithComments {
  int[] a = {
    1, 2, // c
    4 // dddd
  };

  int[] a = {
    1,
    2, // c
    4 // ddddd
  };

  int[] a = {
    1,
    2, // c
    4 // ddddd
  };

  int[] a = {
    1, 2, // c
    4, // ddddd
  };

  int[] a = {
    1,
    2, // c
    44 // dddd
  };

  int[] a = {
    1,
    2, // c
    4 /* d */ // d
  };

  int[] a = {
    1,
    2, // c
    3 // ddddd
    ,
    4
  };

  @A({
    1,
    2, // c
    3 // ddddd
  })
  int a;

  int a =
      f(
          1,
          2, // c
          3 // ddddd
          );

  int a =
      f(
          1, 2, 3 // ddddd
          );

  int a =
      f(
          "%s",
          1,
          2, // c
          3 // ddddd
          );
}
