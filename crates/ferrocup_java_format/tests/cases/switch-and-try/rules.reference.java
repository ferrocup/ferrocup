class Rules {
  int rules() {
    switch (a) {
      case 1 -> b();
      case 2, 3 -> {
        c();
      }

      case 4 -> throw d;
      case null, default -> {}
    }
    switch (a) {
      case String b when c -> d();
      case A.B -> {
        b();
      }
      default -> {}
    }
    int b =
        switch (a) {
          case 1 -> 2;
          default -> {
            yield 3;
          }
        };
    return switch (a) {
      case 1 -> 2;
      default -> 3;
    };
  }

  void longRules() {
    switch (a) {
      case aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
          bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
          ccccccccc ->
          b();
      case aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,
          bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
          cccccccccccc -> {
        b();
      }
      case Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbbb
          when cccccccccccccccccccccccccc() ->
          d();
      case Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa _, Bbbbbbbbbbbbbbbbbbbbbbb _
          when cccccccccccccccccccccccccc() ->
          d();
      case aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa ->
          bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb();
      case aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa ->
          bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb();
      case aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa ->
          throw bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb();
    }
  }
}
