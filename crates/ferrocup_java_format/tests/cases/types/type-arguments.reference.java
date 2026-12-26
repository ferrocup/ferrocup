class A<B, C extends D<B>> extends E<B, ? super C> {
  Map<String, List<? extends B[]>> a = new HashMap<>();

  Map<Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, Ccccccccccccccccccccccccccccccccccccccccccccccc>
      dddddddd;

  Map<
          Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
          Ccccccccccccccccccccccccccccccccccccccccccccccccccccccccc>
      d;

  List<
          ? extends
              Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb>
      d;

  Map<
          // e
          B, C>
      f;

  Map<
          B, // e
          C>
      f;
}

class Gggggggggg
    extends Hhhhhhhhhh<
        Iiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiii, Jjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjj> {}

class Gggggggggg extends H
    implements Hhhhhhhhhh<
            Iiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiiii, Jjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjj>,
        K {}
