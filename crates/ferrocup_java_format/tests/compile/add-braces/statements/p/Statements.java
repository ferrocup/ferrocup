package p;

import java.util.List;

class Statements {
  int a;

  int b(int c, List<String> d) {
    if (c > 1) a++; else if (c > 2) a--; else return c;
    if (c > 1) if (c > 2) a++; else a--;
    if (c > 1) { if (c > 2) a++; } else a--;
    while (c > 3) if (c-- > 4) continue; else break;
    do c++; while (c < 5);
    do if (c > 1) break; else c++; while (c < 5);
    e: for (int f = 0, g = 1; f < g; f++, g--) for (String h : d) if (h.isEmpty()) continue e; else break e;
    for (;;) if (c++ > 9) break;
    while (c < 9) switch (c) { case 1: if (a > 1) break; default: c++; }
    while (c < 9) try { c++; } finally { a++; }
    if (c > 1) synchronized (this) { a++; }
    if (c > 1) i: a++;
    if (c > 1) throw new IllegalStateException("" + (c > 2 ? 1 : 2));
    if (c > 1) /* a */ a++; /** @deprecated */ @Deprecated int j = c; // b
    if (c > 1) new Object() { int k() { if (a > 1) return 1; else return 2; } }.k();
    return j;
  }

  void empty(int c) {
    if (c > 1) ;
    if (c > 1) ; else ;
    if (c > 1) ; else a++;
    while (c++ < 1) ;
    do ; while (c++ < 3);
    for (; c < 4; c++) ;
    for (int d : new int[c]) ;
  }

  int definite(boolean c) {
    final int d;
    if (c) d = 1; else d = 2;
    int e;
    while (true) if (c) { e = 1; break; }
    for (;;) return d + e;
  }

  void endless() { while (true) ; }
}
