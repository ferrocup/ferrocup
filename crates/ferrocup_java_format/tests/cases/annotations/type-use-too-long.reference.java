class Created {
  void m() {
    Object b =
        new @Annotationxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
        Typexxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx();
  }
}

class Cast {
  void m() {
    Object bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb =
        (@Annotationxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
            Typexxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx)
            o;
  }
}

class Arguments {
  List<
          @Annotationxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
          Typexxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx>
      field;
  Map<
          @Annotationxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
          Typexxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx,
          @Annotationxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
          Typexxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx>
      f2;
}

class Joined {
  void m() {
    Object o =
        (@Annotationxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
                Typexxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
                & @Annotationxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
                Typexxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx)
            o;
    f(
        @Annotationxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
            Typexxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
            ::new);
    catchxx(
        (@Annotationxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
            Typexxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx x) -> 1);
  }
}

class Bounded<
    X extends
        @Annotationxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
            Typexxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx> {
  Class<
          ? extends
              @Annotationxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
              Typexxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx>
      c;
}

class TypeArguments {
  void m() {
    Object c =
        new @AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAnno TTTTTTTTTTTTTTTTTTTTTT<
            UUUUUUUUUUUUUUUUUUUUUUUUUUUUUU>() {};
    Object d =
        (@AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAnno TTTTTTTTTTTTTTTTTTTTTT<
                UUUUUUUUUUUUUUUUUUUUUUUUUUUUUU>)
            null;
    x(
        new @AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAnno TTTTTTTTTTTTTTTTTTTTTT<
            UUUUUUUUUUUUUUUUUUUUUUUUUUUUUU>());
  }

  @AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAnno
  TTTTTTTTTTTTTTTTTTTTTT<UUUUUUUUUUUUUUUUUUUUUUUUUUUUUU> ret() {
    return null;
  }
}
