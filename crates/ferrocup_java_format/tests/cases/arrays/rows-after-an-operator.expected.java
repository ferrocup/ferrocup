class A {
  B<C, D> a =
      F.of(
          "a", 1,
          "b", 2);
  B<C<D>> b =
      F.of(
          "a", 1,
          "b", 2);
  B<C<int[]>> c = {
    1, 2, 3,
    4, 5, 6
  };

  void d() {
    e(f ->
        F.of(
            "a", 1,
            "b", 2));
    e(
        g
            == F.of(
                "a", 1,
                "b", 2));
    e(
        g
            && F.of(
                "a", 1,
                "b", 2));
    g +=
        F.of(
            "a", 1,
            "b", 2);
    e(
        g
            > F.of(
                "a", 1,
                "b", 2));
    e(
        B::c,
        F.of(
            "a", 1,
            "b", 2));
    e(
        g++,
        F.of(
            "a", 1,
            "b", 2));
    B<C<D>> h =
        F.of(
            "a", 1,
            "b", 2);
  }

  void i(int... j) {
    int[] k = {
      1, 2, 3,
      4, 5, 6
    };
  }
}
