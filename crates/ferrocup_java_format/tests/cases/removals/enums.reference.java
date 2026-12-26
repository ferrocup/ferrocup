enum Constants {
  A,
  B;
}

enum Twice {
  A,
  B;
}

enum Comma {
  A,
  B,
  ;
}

enum Members {
  A() {};
  int b;

  void c() {}
}

enum NoConstant {
  ;
  int a;
}

enum Empty {}

enum EmptyTwice {}

class Outer {
  enum Inner {}

  enum Other {
    A;
  }
}
