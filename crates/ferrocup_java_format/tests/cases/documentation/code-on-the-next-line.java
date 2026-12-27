/**
 * The line ends right after the name of the tag: {@code
 * List a = b} and {@literal
 * a < b}. In code of two lines only the first is joined, {@code
 *   int a  =  1;
 *     int b;}, and the spaces in it stay.
 *
 * <p>{@code
 * int c;} starts a paragraph.
 *
 * <ul>
 *   <li>{@code
 *       int d;} starts an item, and here is one ({@code
 *       int e;}) in brackets, where the page would have one space less.
 *   <li>The same goes for ({@literal
 *       a > b}), and for the text that would come to start a line right there ({@literal abcd e}) too.
 * </ul>
 *
 * @see #a a label {@code
 *     b}
 */
class CodeOnTheNextLine {
  /**
   * An element that shows its lines, <pre>{@code
   *   int a;}</pre>
   *
   * @return {@code
   *     true} if so
   */
  boolean a;

  /** {@return the {@code
   *  int} of it} */
  int b;
}
