class A {
  String a =
      b
          ? "a b c d e f g h i j k l m n o p q r s t u v w x y z a b c d e f g h i j k l m n o p q"
              + " r s t u v w x y z a b c d e f g h i j k l m n o p q r s t u v w x y z a b c d e"
              + " f g h i j k l m n o p q r s t u v w x y z a b c d e f g h i j k l m n o p"
          : c;
  String d =
      ("a b c d e f g h i j k l m n o p q r s t u v w x y z a b c d e f g h i j k l m n o p q r s t"
          + " u v w x y z a b c d e f g h i j k l m n o p q r s t u v w x y z a b c d e f g h i j"
          + " k l m n o p q r s t u v w x y z a b c d e f g h i j k l m n o p");

  String e() {
    return "a b c d e f g h i j k l m n o p q r s t u v w x y z a b c d e f g h i j k l m n o p q r"
        + " s t u v w x y z a b c d e f g h i j k l m n o p q r s t u v w x y z a b c d e f"
        + " g h i j k l m n o p q r s t u v w x y z a b c d e f g h i j k l m n o p";
  }

  String f() {
    return ("a b c d e f g h i j k l m n o p q r s t u v w x y z a b c d e f g h i j k l m n o p q"
        + " r s t u v w x y z a b c d e f g h i j k l m n o p q r s t u v w x y z a b c d e"
        + " f g h i j k l m n o p q r s t u v w x y z a b c d e f g h i j k l m n o p");
  }

  String g() {
    return "a b c d e f g h i j k l m n o p q r s t u v w x y z a b c d e f g h i j k l m n o p q r"
        + " s t u v w x y z a b c d e f g h i j k l m n o p q r s t u v w x y z a b c d e f"
        + " g h i j k l m n o p q r s t u v w x y z a b c d e f g h i j k l m n o p"
        + a;
  }

  void h() {
    a =
        switch (b) {
          default:
            yield "a b c d e f g h i j k l m n o p q r s t u v w x y z a b c d e f g h i j k l m n"
                + " o p q r s t u v w x y z a b c d e f g h i j k l m n o p q r s t u v w x y"
                + " z a b c d e f g h i j k l m n o p q r s t u v w x y z a b c d e f g h i j"
                + " k l m n o p";
        };
    assert b
        : "a b c d e f g h i j k l m n o p q r s t u v w x y z a b c d e f g h i j k l m n o p q r"
            + " s t u v w x y z a b c d e f g h i j k l m n o p q r s t u v w x y z a b c d e f g"
            + " h i j k l m n o p q r s t u v w x y z a b c d e f g h i j k l m n o p";
    throw "a b c d e f g h i j k l m n o p q r s t u v w x y z a b c d e f g h i j k l m n o p q r"
        + " s t u v w x y z a b c d e f g h i j k l m n o p q r s t u v w x y z a b c d e f g"
        + " h i j k l m n o p q r s t u v w x y z a b c d e f g h i j k l m n o p";
  }
}
