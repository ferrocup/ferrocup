package example;

/** Größe, 大きさ, размер: words with characters outside ASCII, and one outside the BMP: 🚀. */
class OutsideAscii {
  // Each of these is as wide as its characters, and not as its bytes.
  String größe = "äöü" , 大きさ="日本語の文字列は幅が広いので、行の長さを数えるときに二つ分になる" ;
  char rocket() { return "🚀".charAt( 0 ); }
  void print(){ System.out.println("Ünïcödé " + größe + " und noch etwas mehr Text für die Zeile " + 大きさ); }
}
