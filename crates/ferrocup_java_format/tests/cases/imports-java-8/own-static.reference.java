package p;

import static p.OwnStatic.In.*;

import q.B;

class OwnStatic {
  static class In extends B {
    static int X = 1;
  }

  int y = X;
}
