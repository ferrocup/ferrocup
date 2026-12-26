class Short extends Base implements One, Two {}

class HandlerWithALongName extends AbstractHandlerWithALongName
    implements FirstInterface, SecondInterface {}

class Registry extends AbstractRegistryWithALongName
    implements FirstVeryLongInterfaceName,
        SecondVeryLongInterfaceName,
        ThirdVeryLongInterfaceName {}

class AlsoLongerThanTheLineWithoutAnyClauseAfterItXXXXXXXXXXXXXXXXXXXXXXX
    extends SomethingThatDoesNotFitOnTheLine {}

interface Extending
    extends FirstVeryLongInterfaceName, SecondVeryLongInterfaceName, ThirdVeryLongInterfaceName {}

sealed interface Shape
    permits Circle, Square, RectangleWithAVeryLongName, TriangleWithAVeryLongName, Other {}

sealed class Both<A, B> extends AbstractRegistryWithALongName<A>
    implements FirstVeryLongInterfaceName<A>, SecondOne
    permits Circle, Square, RectangleWithAVeryLongName, TriangleWithAVeryLongName {}

enum Level
    implements
        FirstVeryLongInterfaceName, SecondVeryLongInterfaceName, ThirdVeryLongInterfaceName,
        FourthVeryLongInterfaceName {}

enum ShortLevel implements One, Two {}

record Pair<A, B>(A a, B b) implements One, Two {}

record Pair2<A, B>(A a, B b)
    implements FirstVeryLongInterfaceName, SecondVeryLongInterfaceName, Third {}

@interface Marker {}

@interface Marker2 {
  int a() default 1;
}

class E /* a */ extends /* b */ F /* c */ {}

class G
    // a
    extends H {}
