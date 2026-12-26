/**
 * The words of a line are filled up to the code, and here the line ends inside of it:
 * {@code List a = b}. Here it ends in an element: the words of the line are filled up to it and not
 * further, <code>int a = 1;</code>. Spaces in code stay: {@code a  =  b}. A value is not broken:
 * {@value #A_CONSTANT_WITH_A_NAME_THAT_IS_LONG}. An image: <img alt="a   text" src="b.png">.
 */
class Code {
  static final int A_CONSTANT_WITH_A_NAME_THAT_IS_LONG = 1;
}
