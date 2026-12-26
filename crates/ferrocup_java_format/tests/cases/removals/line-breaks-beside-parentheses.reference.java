class LineBreaksBesideParentheses {
  A a =
      b(
          // c

          d -> e);

  A a =
      b(
          c

          // d
          -> e,
          f);
}
