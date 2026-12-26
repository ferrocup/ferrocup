package p;

import q.B;
import static p.OwnStatic.In.*;

class OwnStatic {
  static class In extends B {
    static int X = 1;
  }

  int y = X;
}
