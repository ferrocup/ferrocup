package p;

import r.Third; // third
import static q.Second.make;
/* second */ import q.Second;
import java.util.*;
import java.io.File;
import static java.lang.Math.*;

/** @deprecated Marks the class, whatever the imports are. */
public class User extends Third {
  Second second = make();
  List<File> files = new ArrayList<File>();
  double root = sqrt(max(1, 2));
}
