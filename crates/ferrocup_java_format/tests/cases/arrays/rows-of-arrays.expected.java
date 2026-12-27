class RowsOfArrays {
  int[][] a = {
    {1, 2, 3},
    {
      1, 2, 3,
    },
    {1, 2, 3},
    {1, 2, 3},
    {
      1, 2, 3,
    },
    {1, 2, 3},
    {
      1, 2, 3,
    },
    {
      1, 2, 3,
    }
  };
  int[][] a = {
    {1, 2, 3}, {1, 2, 3},
    {1, 2, 3}, {1, 2, 3}
  };
  Object[][] a = {
    {},
    {
      {"some longer text here", 1},
      {"some longer text here", 2},
      {"some longer text here", 3},
      {4, 5}
    },
    {{"b", 2}},
    {{"c", 3}}
  };
  Object[][] cases = {
    {"a", 1},
    {"b", new String[] {"some longer text here", "some longer text here", "some longer text here"}},
    {"c", 3},
    {"d", 4}
  };
  Object[][] a = {
    {"b", 1}, /* c */ {"d", 2}, // e
    // f
    {"g", 3}, {"h", 4}
  };
  Object[][] a = {
    {"b", 1}, // c
    {"d", 2}, {"e", 3}, {"f", 4}
  };
  Object[][] a = {
    {"b", 1},
    {
      "d",
      // c
      2
    },
    {"e", 3},
    {"f", 4}
  };
  Object[][] a = {
    {"some longer text here", 1}, c("some longer text here"), {"some longer text here", "and here"},
    {"d", 1}, e("f"), {"g", "h"}
  };
  Object[][][] a = {
    {
      {1, 2}, {3, 4},
      {5, 6}, {7, 8}
    },
    {{1}},
    {{2, 3}},
    {{4}}
  };
  Object[][] a = {
    {},
    {1, 2},
    {
      /* b */
    },
    {3, "c"},
    {"d", 4},
    {}
  };
}
