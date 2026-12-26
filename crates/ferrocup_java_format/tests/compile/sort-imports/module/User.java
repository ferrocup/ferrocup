import java.util.function.Function;
import module java.logging;
import module java.base;
import static java.util.Map.entry;

class User {
  Logger logger = Logger.getLogger("a");
  Map.Entry<String, String> pair = entry("b", "c");
  Function<String, String> same = Function.identity();
}
