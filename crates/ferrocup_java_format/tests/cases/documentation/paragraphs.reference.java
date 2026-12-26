/**
 * First paragraph, without stars.
 *
 * <p>Second paragraph.
 */
class Paragraphs {
  /**
   * The first paragraph has some words that are filled, so that each line has as many of them as
   * fit. It goes on.
   *
   * <p>The second starts with its marker on a line of its own.
   *
   * <p>The third has none, and
   *
   * <p>the fourth has one in the middle of a line.
   *
   * <p>The fifth has spaces after it.
   *
   * <p class="note">The sixth has an attribute.
   */
  int filled;

  /**
   * A marker before the first word goes.
   *
   * <p><em>Emphasis</em> starts a paragraph, as {@link Object} or <a href="b">text</a> does.
   *
   * <p>{@link Object} <br>
   * A line break<br>
   * and another. <br>
   * The end.
   */
  int inline;
}
