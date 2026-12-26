package p;

/** Text that is before a tag. @deprecated is here in the middle of a line, and has text after it, and marks nothing.
 * It goes on. */
public class Deprecated {
  /**@deprecated*/
  public int atTheStart;

  /** Text.
   *
   *
   *     @deprecated   with   a   text  */
  public int onALine;

  /**
   ** @deprecated
   */
  public int afterStars;

  /** Words that go on for so long that the next word would be the first of a line, if it could @deprecated be. */
  public int inTheText;

  /** <p>@deprecated */
  public int afterAMarker;

  /** a<br>@deprecated b */
  public int afterABreak;

  /**
   * {@code
   * @deprecated }
   */
  public int inCode;

  /** {@code a
   *   b @deprecated   c } and   text */
  public int inTheTextOfCode;

  /**
   * <pre>
   * @deprecated
   * </pre>
   */
  public int inPreformattedText;

  /**
   * @see   Object
   * @deprecated. */
  public int withAPoint;

  /** Text   and more.
   * @deprecated the one
   * @deprecated the other
   * @return   nothing */
  public void twice() {}

  /**   - @deprecated */
  public int inAList;

  /*** @deprecated */
  public int afterFourStars;

  /** Text of the
   *  @deprecated**/
  public int beforeStars;

  /** Text of   the
   *  {@literal @}deprecated */
  public int writtenAsText;

  @java.lang.Deprecated /** Text   that
   * @deprecated is late */ public int afterAnAnnotation;

  /** Text. *//** @deprecated   the last */
  public int second;
}
