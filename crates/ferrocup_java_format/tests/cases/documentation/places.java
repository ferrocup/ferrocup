/** The
 * package. */
package p;

/**   The
  type. */
@Deprecated
enum Places {
  /** A
   * constant. */
  A,
  /** Another. */ B;

  /**
   * A method that has a parameter with a comment, and a comment that is of nothing in its body.
   */
  <T> void method(/** A   parameter. */ int a) {
    /** A   local variable. */
    int b = 1;
    /**
     * Nothing.
     */
  }

  class Inner {
    class Deeper {
      /** A comment at a deeper place has less room for its words, so that this one is not on one line.
       */
      int field;
    }
  }
  /** The   end. */
}
