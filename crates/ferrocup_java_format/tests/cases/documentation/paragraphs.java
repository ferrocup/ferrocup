/** First paragraph,
    without   stars.

    Second paragraph.
 */
class Paragraphs {
  /**
   * The first paragraph has some words that are filled, so that each line has as many of them as fit.
   * It goes on.
   * <p>
   * The second starts with its marker on a line of its own.
   *
   * The third has none, and <P>the fourth has one in the middle of a line.
   *
   *
   * <p>  The fifth has spaces after it.</p>
   *
   * <p class="note"> The sixth has an attribute.
   */
  int filled;

  /**
   * <p>A marker before the first word goes.
   *
   * <em>Emphasis</em> starts a paragraph, as {@link Object} or <a href="b">text</a> does.
   *
   * {@link Object}
   * <br/>A line break<br>and another. <br>
   * The end.
   */
  int inline;
}
