class Comments {
  void comments() {
    foo(
        x -> // c
        {
          a();
        });
    foo(x -> /* c */ a());
    foo(x -> /* c */ {
      a();
    });
    foo(x /* c */ -> {
      a();
    });
    foo(/* c */ x -> {
      a();
    });
    foo( // c
        x -> {
          a();
        });
    foo(
        // c
        x -> {
          a();
        });
    foo(
        (a, // c
            b) -> {
          a();
        });
    foo((a, /* c */ b) -> {
      a();
    });
    foo((/* c */ a, b) -> {
      a();
    });
    foo((/* c */ ) -> {
      a();
    });
    foo(
        (
            // c
            ) -> {
          a();
        });
    foo(
        x -> {
          a();
        } // c
        );
    foo(x -> {
      a();
    } /* c */);
    foo(
        x -> {
          a();
        }
        // c
        );
    foo(
        x -> a() // c
        );
    foo(
        x -> a()
        // c
        );
    foo(x ->
        // c
        a());
    foo(x ->
    // c
    {
      a();
    });
    foo(x -> { // c
      a();
    });
    foo(x -> {
      // c
    });
    foo(
        x // c
        -> {
          a();
        });
  }
}
