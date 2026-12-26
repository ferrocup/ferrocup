package p;

/** javac lets a pattern variable out of the body of a `do` that is no block. */
class Loops {
  static String v = "field";

  static int n;

  Object o() { return "p" + n; }

  void a(Object a) { System.out.println(a); }

  void ofAnIf() {
    do if (!(o() instanceof String v)) return; while (n++ < 1);
    a(v);
  }

  void ofALoopWithALabel() {
    do b: while (!(o() instanceof String v)) n++; while (n++ < 1);
    a(v);
  }

  void ofAFor() {
    do for (; !(o() instanceof String v); ) n++; while (n++ < 1);
    a(v);
  }

  void ofADo() {
    do do n++; while (!(o() instanceof String v)); while (n++ < 1);
    a(v);
  }

  void inTheCondition() {
    do if (!(o() instanceof String w)) return; while (w.length() > 9);
    do if (n > 1) if (o() instanceof String x) a(x); while (n++ < 1);
    do a(o() instanceof String y ? y : n); while (n++ < 1);
  }
}
