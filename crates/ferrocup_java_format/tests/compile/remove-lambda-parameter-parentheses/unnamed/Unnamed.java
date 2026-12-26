import java.util.function.Function;

class Unnamed {
  Function<Object, Object> field = (_) -> 1;

  Function<Object, Object> method(int a) {
    return switch (a) {
      case 1 -> (b) -> b;
      default -> {
        yield (b) -> a;
      }
    };
  }
}
