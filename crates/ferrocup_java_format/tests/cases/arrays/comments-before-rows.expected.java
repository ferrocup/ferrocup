class CommentsBeforeRows {
  Object a = {
    /* b */
    // c
    {1, 2},
    {3, 4}
  };

  Object a = {
    /* b */
    /* c */
    {1, 2},
    {3, 4}
  };

  Object a = {/* b */ /* c */ {1}, {2}, {3}, {4}};

  Object a = {
    /* b */
    {1, 2},
    {3, 4}
  };

  Object a = {
    /* b */ {1, 2},
    {3, 4}
  };
}
