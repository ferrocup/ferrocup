package p;

import q.B;
import static p.D.In.*;

public class D {
  static class In extends B {
    static int X = 1;
  }

  int y = X;
}
