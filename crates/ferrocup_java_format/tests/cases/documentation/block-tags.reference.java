/**
 * The text.
 *
 * @param <T> the type
 * @author Somebody
 * @version 1.0
 */
class BlockTags<T> {
  /**
   * @param first the description of a parameter that is so long that it has to go on another line,
   *     which is indented
   * @param second the description on a line of its own
   * @param third one paragraph
   *     <p>another paragraph
   *     <p>a third paragraph
   * @param fourth
   * @return the value
   * @throws IllegalStateException when the state is not legal
   * @see Object#equals(Object) the method that compares one object with another object, which is
   *     long
   * @see "The Book"
   * @see <a href="https://example.com/">A page</a>
   * @custom.tag that no tool knows
   * @since 1
   */
  int method(int first, int second, int third, int fourth) {
    return 1;
  }

  /**
   * Text.
   *
   * @deprecated Use another field, which has a name that is long enough for this line to be filled
   *     by it.
   */
  int old;

  /**
   * A line that is long enough for the word that marks a declaration to come to its end, as
   * here @deprecated is not.
   */
  int notOld;
}
