import java.util.function.BiFunction;
import java.util.function.Function;
import java.util.function.IntFunction;

class Names {
  IntFunction<Object> field = (a) -> a;
  Function<Object, Object> var = (var) -> var, record = (record) -> record;
  Function<Object, Object> yield = (yield) -> { return yield; };
  Object cast = (Function<String, Object> & java.io.Serializable) (a) -> a.length();
  BiFunction<Integer, Integer, Integer> two = (a, b) -> a + b;

  static <T, R> R apply(Function<T, R> function, T value) {
    return function.apply(value);
  }

  static String apply(IntFunction<String> function) {
    return function.apply(1);
  }

  Function<Object, Function<Object, Object>> nested(boolean flag) {
    apply((a) -> "" + a);
    apply((String a) -> a, "b");
    apply( /* c */ (a) /* d */ -> new Object() {
      Function<Object, Object> b = (c) -> a;
    }, "e");
    return flag ? (a) -> (b) -> a : (a) -> { return (b) -> b; };
  }
}
