class AtSignAfterAQuote {
  /**
   * a <img src="x"
   * alt="y"> @since x
   */
  int a0;

  /**
   * a <img src='x'
   * alt=''/> @since x
   */
  int a1;

  /**
   * a <img
   * alt="y" b=c d> @since x
   */
  int a2;

  /**
   * a <img alt="
   * y" b="c"> @since x
   */
  int a3;

  /**
   * a <img alt="y"
   * b=c> @since x
   */
  int a4;

  /**
   * a <img alt="y"
   * > @since x
   */
  int a5;

  /**
   * a <img alt="y
   * "> @since x
   */
  int a6;

  /**
   * a <img
   * alt="@b">
   */
  int a7;

  /**
   * a <img
   * alt=" @b">
   */
  int a8;

  /**
   * a <img
   * alt="b @b">
   */
  int a9;

  /**
   * a <img
   * alt=@b>
   */
  int a10;

  /**
   * a <img
   * alt="{@code}@b">
   */
  int a11;

  /**
   * a <img
   * alt="&amp;@b">
   */
  int a12;

  /**
   * a <img alt="b" c="@b">
   */
  int a13;

  /**
   * a <img
   * b="c" d="@e">
   */
  int a14;

  /**
   * a <img
   * b=c d="@e">
   */
  int a15;
}
