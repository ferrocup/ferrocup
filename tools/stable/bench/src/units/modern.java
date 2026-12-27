public sealed interface Shape_N_ permits Circle_N_, Square_N_, Group_N_ {
    /** Twice the size. */
    default Shape_N_ twice() {
        return switch (this) {
            case Circle_N_(double radius) -> new Circle_N_(radius * 2);
            case Square_N_(var side) when side > 0 -> new Square_N_(side * 2);
            case Square_N_ square -> square;
            case Group_N_(Shape_N_ left, Group_N_(var inner, _)) -> new Group_N_(left.twice(), inner);
            case Group_N_ group -> {
                var left = group.left().twice();
                yield new Group_N_(left, group.right());
            }
        };
    }
}

record Circle_N_(double radius) implements Shape_N_ {
    Circle_N_ {
        if (radius < 0) {
            throw new IllegalArgumentException("""
                A radius is not negative:
                  it is a length, and "zero" is the least.
                """);
        }
    }
}

record Square_N_(@Deprecated double side) implements Shape_N_ {
    static final Square_N_ UNIT = new Square_N_(1);
}

record Group_N_(Shape_N_ left, Shape_N_ right) implements Shape_N_ {
    static String name_N_(Object value) {
        if (value instanceof Group_N_(Circle_N_ circle, var other) && circle.radius() > 1) {
            return "a circle of %s and %s".formatted(circle.radius(), other);
        }
        return switch (value) {
            case null, default -> "nothing";
            case Integer number when number > 10 -> "many";
            case Integer _ -> "few";
            case String text -> text;
        };
    }
}

non-sealed class Open_N_ implements Drawn_N_ {
    enum Color { RED, GREEN, BLUE }

    int code(Color color) {
        return switch (color) {
            case RED, GREEN -> 1;
            case BLUE -> 2;
        };
    }
}

