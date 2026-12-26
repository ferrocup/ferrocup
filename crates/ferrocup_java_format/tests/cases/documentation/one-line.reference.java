/** A type. */
class OneLine {
  /***/
  int none;

  /** */
  int empty;

  /** */
  int emptyLines;

  /** Without spaces. */
  int spaces;

  /** Stars at the end. */
  int stars;

  /**
   * Text that fits on its line together with the marks around it and the spaces of its indent ab.
   */
  int fits;

  /**
   * Text that fits on its line, but for the marks around it and with the spaces of its indent abcd.
   */
  int tooLong;

  /**
   * @return the value
   */
  int tag() {
    return 1;
  }

  /***
   * A banner   is as any other comment.
   */
  int banner;
}
