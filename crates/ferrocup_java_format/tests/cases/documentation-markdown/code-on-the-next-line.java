/// The line ends right after the name of the tag: {@code
/// List a = b} and {@literal
/// a < b}. In code of two lines only the first is joined, {@code
///   int a  =  1;
///     int b;}, and the spaces in it stay.
///
/// - An item with {@code
///   int c;} in it, and one ({@code
///   int d;}) in brackets, where the page would have one space less.
/// - The same goes for ({@literal
///   a > b}), and for the text that would come to start a line right there ({@literal abcd e}).
///
/// > In a quote {@code
/// > int e;} has the mark in it.
///
/// ```
/// a {@code
/// b}
/// ```
///
/// @return {@code
///     true} if so
class CodeOnTheNextLine {}
