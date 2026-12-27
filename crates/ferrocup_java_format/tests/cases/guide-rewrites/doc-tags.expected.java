/**
 * Block tags in another order than the guide's.
 *
 * @param <T> the type
 * @deprecated Use another class.
 */
class DocTags<T> {
  /**
   * Each kind, twice.
   *
   * @param second the second
   * @param first the first
   * @return the count
   * @throws IllegalStateException when it is closed,
   *     <ul>
   *       <li>or never open
   *     </ul>
   *
   * @exception IllegalArgumentException when the first is negative
   * @deprecated Use {@link #other}.
   */
  int kinds(int second, int first) {
    return first;
  }

  /**
   * One tag before them, and others after.
   *
   * @see #kinds
   * @param first the first
   * @return the count
   * @since 1.0
   * @hidden
   */
  int others(int first) {
    return first;
  }

  /**
   * In order.
   *
   * @param first the first
   * @return the count
   */
  int sorted(int first) {
    return first;
  }

  /**
   * A comment that cannot be laid out:<br>@see is a word here.
   *
   * @return the count
   * @param first the first
   */
  int moved(int first) {
    return first;
  }

  // @formatter:off
    /**
     * In a region.
     *
     * @return the count
     * @param first the first
     */
    int region(int first) {
        return first;
    }
    // @formatter:on
}
