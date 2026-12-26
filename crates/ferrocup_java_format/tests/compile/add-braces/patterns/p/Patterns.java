package p;

/** Which statements a pattern variable is in scope of depends on what completes. */
class Patterns {
  int a(Object b) {
    if (!(b instanceof String c)) return 1;
    if (!(b instanceof String d)) throw new IllegalStateException(); else c.length();
    while (!(b instanceof Integer e)) b = 1;
    if (b instanceof String f && f.length() > 1) return f.length(); else return c.length() + d.length() + e;
  }

  int g(Object h) {
    if (!(h instanceof String i)) for (;;) ;
    return i.length();
  }
}
