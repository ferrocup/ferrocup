class CommentBeforeAComma {
  int[] a = {
    1 // b
        , 2, // c
    3, 4
  };

  int[] a = {
    // b
    1,
    2,
    3,
    4,
    5,
    6,
    7,
    8,
    9,
    10,
    11,
    12,
    13,
    14,
    15,
    16,
    17,
    18,
    19,
    20,
    21,
    22,
    23,
    24,
    25,
    26,
    27
  };

  int[] a = {
    1, 2,
    3 // b
        , 4
  };

  int[] a = {
    1, 2,
    3, 4 // b
        ,
  };

  int[] a = {
    1, 2, // b
    3, 4
  };

  String[] a = {
    "aaaaaaaaaa", "bbbbbbbbbb",
    "cccccccccc" // b
        , "dddddddddd"
  };

  int[][] a = {
    {1}, {2},
    {3} // b
    , {4}
  };

  int[][] a = {
    {
      1, 2 // b
      , 3
    },
    {4, 5}
  };

  @A({
    1, 2,
    3 // b
        , 4
  })
  int a;
}
