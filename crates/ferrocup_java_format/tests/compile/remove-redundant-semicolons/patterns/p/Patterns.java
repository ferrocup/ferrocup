package p;

/** The `;` that is alone after a label is all that parts it from the next one. */
class Patterns {
  int a(Object b) {
    switch (b) {
      case String c: ;
      default: ; ;
    }
    switch (b) { case String c: ; /* d */ ; default: b(); ; }
    switch (b) { case String c -> { ; } case Integer d when d > 1 -> { ; b(); ; } default -> { } } ;
    return 1;
  }

  void b() { ; } ;
}
