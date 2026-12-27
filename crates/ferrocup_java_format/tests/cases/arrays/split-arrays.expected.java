class SplitArrays {
  int[][] a = {
    {1000000}, {1000001}, {1000002}, {1000003}, {1000004}, {1000005}, {1000006}, {1000007},
    {1000008}, {1000009}, {2000000}, {2000001}, {3}
  };
  int[][] a = {{1}, {2}};
  Object[][] a = {
    {1, 2},
    3, // ccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
    {4, 5},
    6
  };
  Object[][] a = {
    {someLongerNameHere},
    {andHere},

    /* b */ {someLongerNameHere},
    {andHere}, // cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc
    {d}
  };
  Object[][] a = {
    {1, 2},
    {3, 4},
    /* b
     * some longer text here, some longer text here */ {someLongerNameHere, 5},
    {andHere, 6}
  };
  Object[][] a = {
    {1, 2}, {3, 4}, /* b
    c */
    /* d
     * e */
    {5, 6}, {7, 8}
  };
  Object[][] a = {
    {1, 2},
    {3},
    {4, 5},
    {6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30}
    /* b
     * c */
  };
  Object[][] a = {
    {1},
    {2} /* b
         * c */
  };
  Object[][] a = {
    {1}
    /* b
     * c */
  };
  Object[][] a = {
    {1, 2},
    {3, 4} /* b
            * c */,
    {5, 6},
    {7, 8}
  };
  Object[][] a = {
    {1, 2},
    {3, 4},
    {5, 6},
    {7, 8} /* b
            * c */
  };
  Object[][] a = {
    /* b
     * c */ {1},
    {2},
    {3},
    {4}
  };
  Object[][] a = {
    /* b
     * c */ {1, 2},
    3,
    {4, 5},
    6
  };
  Object[][] a = {
    /* b
     * c */
    {1, 2}, {3, 4},
    {5, 6}, {7, 8}
  };
  Object[][] a = {
    {1},

    /* b */ {2},
    {3}
  };
}
