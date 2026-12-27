package p;

/**
 * A class.
 *
 * @deprecated Use another.
 * @param <T> the type
 */
public class Order<T> {
  /**
   * @deprecated Not {@code
   * @deprecated code}.
   * @throws IllegalStateException never
   * @return one
   * @param a a number
   */
  public int allOfThem(int a) {
    return 1;
  }

  /**
   * @return one, and {@code @deprecated} in the middle of a line
   * @param a a number
   */
  public int notMarked(int a) {
    return 1;
  }

  /**
   * @see Object
   * @deprecated
   * @since 1
   * @param a a number */
  public int amongOthers(int a) {
    return 1;
  }

  /** @return two
   * @param a a number
   * @deprecated*/
  public int atTheEnd(int a) {
    return 2;
  }
}
