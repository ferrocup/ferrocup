package example.shapes;

import module java.base;

/// Shapes, and what can be said of them.
///
/// - a **circle** has a radius
/// - a `square` has a side
///
/// ```java
/// Shapes.area(new Shapes.Circle(1));
/// ```
public sealed interface Shapes permits Shapes.Circle, Shapes.Square {
  record Circle(double radius) implements Shapes { Circle { if (radius<0) throw new IllegalArgumentException("negative"); } }
  record Square(double side) implements Shapes {}

  /// The area of a shape.
  /// @param shape the shape
  static double area(Shapes shape) {
    return switch(shape) { case Circle(var radius) when radius == 0 -> 0; case Circle(double radius) -> Math.PI*radius*radius; case Square(var side) -> { yield side * side; } };
  }

  String TEXT = """
      A text block keeps its lines,
        and their   spaces.
      """;
}
