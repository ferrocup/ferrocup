/**
 * Text before.
 *
 * <h2>A heading</h2>
 *
 * Text after it.
 *
 * <blockquote>
 * A quote.
 * </blockquote>
 *
 * Text after it.
 *
 * <pre>
 *   preformatted     text
 *
 *     with   lines
 * </pre>
 *
 * Text after it.
 *
 * <pre class="code">one   line</pre>
 *
 * <table>
 *   <tr><td>a   b</td></tr>
 *   <tr><td>  <table><tr><td>c</table></td></tr>
 * </table>
 *
 * Text after it.
 * <!-- a   comment
 *      of  HTML -->
 * Text after it.
 * <!-- another -->
 *
 * <pre>
 *   a();   // in a block tag too
 * </pre>
 *
 * @author somebody
 *     <pre>
 *   b();
 * </pre>
 *     and text
 */
class Blocks {
  /**
   * <h2>A heading whose </h2>
   *
   * end is apart.
   */
  int headingEnd;
}
