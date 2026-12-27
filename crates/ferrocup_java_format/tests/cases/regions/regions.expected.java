package a;

/** The code from a comment that turns formatting off to the next that turns it on is copied. */
class Regions {
  // @formatter:off
  int[][] grid = {
     {1,0,0},
        {0, 1,  0},
  };
  // @formatter:on

  //@formatter:off
    int   marker  = 1;   // the marker is moved, but the code after it stays
      //   @formatter:on
  int after = 2;

  void statements() {
    a();
    /* @formatter:off */
      b( );   c( );

      /* @formatter:on */
    d();
    //@formatter:off
      e( );
      /*@formatter:on*/
    f();
  }

  void begins() {
    a();
    // @formatter:off
    b( );
  }

  void ends( ) {
    c( );
    // @formatter:on
    d();
  }

  void inAnExpression() {
    int a = b + /* @formatter:off */c*d  /* @formatter:on */ + e;
    foo(a, /* @formatter:off */b,c/* @formatter:on */, d);
    foo(
        a, // @formatter:off
      b,  c
      // @formatter:on
        , d);
    foo(
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, /* @formatter:off */b,c/* @formatter:on */,
        dddddddddddddddddddddd,
        e);
    a.b()
        // @formatter:off
        .c( )
    // @formatter:on
        .d();
  }

  /* @formatter:off *//* @formatter:on */
  void nothingInIt() {}

  // @formatter:off

  // Only   comments.
      /* As they are. */

  // @formatter:on

  void noMarkers() {
    // @formatter:off, because this has other text
    a();
    /**
     * @formatter:off
     */
    b();
    // @formatter:on
    /*
     * @formatter:off
     */
    c();
    // formatter:off
    d();
  }
}
