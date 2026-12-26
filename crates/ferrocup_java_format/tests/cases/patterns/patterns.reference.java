class Patterns {
  void patterns() {
    if (a instanceof B b) {}
    if (a instanceof final B b) {}
    if (a instanceof @C final B b) {}
    if (a instanceof B(C c)) {}
    if (a instanceof B(C c, var d, D(E e, _), F _)) {}
    if (a
        instanceof
        Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            Cccccccccccccccccccccccccccccccccccccccc c,
            Dddddddddddddddddddddddddddddddddddddddd d)) {}
    if (a
        instanceof
        Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            Cccccccccccccccccccccccccccccccccccccccc c,
            Dddddddddddddddddddddddddddddddddddddddd d,
            Eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee e)) {}
    if (a
        instanceof
        Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
            Cccccccccccccccccccccccccccccccccccccccc(Dddddddddddddddddddd e, Ffffffffff d),
            Dddddddddddddddddddddddddddddddddddddddd d,
            Eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee e)) {}
    x =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
            instanceof
            Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
                Cccccccccccccccccccccccccccccccccccccccc c,
                Dddddddddddddddddddddddddddddddddddddddd d);
    x =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
            instanceof Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb;
    x =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
            instanceof
            final Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb;
    x =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
            instanceof
            final B<
                    Cccccccccccccccccccccccccccccccccccccccc,
                    Dddddddddddddddddddddddddddddddddddddddd>
                bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb;
    x = aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa instanceof B<C>(Dddddddddddddddddddddddddddddd d);
    x =
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
            instanceof
            b.C<D>(
                Dddddddddddddddddddd dddddddddddddddddddd,
                Eeeeeeeeeeeeeeeeeeee eeeeeeeeeeeeeeeeeeee);
    x =
        a instanceof B()
            && c instanceof D d
            && eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee instanceof F f;
    switch (a) {
      case B b -> c();
      case C(D d, E e) -> f();
      case D _ -> {}
      case null, default -> g();
    }
    switch (a) {
      case B b when c -> c();
      case C(D d, E e) when d > e -> f();
      case null -> h();
      default -> {}
    }
    switch (a) {
      case B b:
        c();
      case C(D d, E e):
        f();
      case E(_):
        g();
    }
    switch (a) {
      case Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
              Cccccccccccccccccccccccccccccccccccccccc d,
              Dddddddddddddddddddddddddddddddddddddddd e) ->
          c();
      default -> {}
    }
    switch (a) {
      case Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
              Cccccccccccccccccccccccccccccccccccccccc d,
              Dddddddddddddddddddddddddddddddddddddddd e)
          when eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee ->
          c();
      default -> {}
    }
    switch (a) {
      case Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(Cccccccccccccccccccc d, Dddddddddddddddddddd e)
          when eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee ->
          c();
      default -> {}
    }
    switch (a) {
      case Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(Cccccccccccccccccccc _),
          Dddddddddddddddddddddddddddddddddddddddd(_, _),
          E(_) ->
          c();
      default -> {}
    }
    switch (a) {
      case Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb<Cccccccccccccccccccccccccccccccccccccccc>
              dddddddddddddddddddddddddddddddddddddddd ->
          c();
      default -> {}
    }
    x = (A) b;
    x = (A & B) b;
    x = (A) bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.cccccccccccccccccccccccccccccccccccccccc(d);
    x =
        (A)
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
                .cccccccccccccccccccccccccccccc(d)
                .eeeeeeeeeeeeeeeeeeeeeeeeeeeeee();
    x =
        (Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.cccccccccccccccccccccccccccccccccccccccc(d);
    x = (A) (B) cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc;
    x =
        (Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa & Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb)
            cccccccccccccccccccccccccccccccccccccccc;
    x =
        (Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa & Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
                & Cccccccccccccccccccccccccccccccccccccccc)
            cccccccccccccccccccccccccccccccccccccccc;
    x =
        (A)
            x -> {
              b();
            };
    x = (A) x -> bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(cccccccccccccccccccccccccccccccccccccccc);
    x = (A) () -> b;
    x = (int) -a;
    foo((A) bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.cccccccccccccccccccccccccccccccccccccccc(d));
  }

  void components() {
    if (o
        instanceof
        CustomerOrderPaymentWithLongNameForTest(
            CustomerAccountName name,
            PaymentMethodKind kind,
            int cc)) {}
    if (o
        instanceof
        CustomerOrderPaymentWithLongNameForTestCustomerOrderPaymentWithLongNameForTestaaaaaaa(
            _,
            _,
            _,
            _,
            _,
            _)) {}
    if (o
        instanceof
        CustomerOrderPaymentWithLongNameForTestCustomerOrderPaymentWithLongNameForTestaaaaaaa(
            int aaaaaaaaaa)) {}
    if (o
        instanceof
        CustomerOrderPaymentWithLongNameForTestCustomerOrderPaymentWithLongNameForTestaaaaaaa(
            A(int aaaa, int b),
            int aaaaaaaaaa)) {}
    if (o
        instanceof
        CustomerOrderPaymentWithLongNameForTestCustomerOrderPaymentWithLongNameForTestaaaaaaa(
            A(int aaaa, int b))) {}
    if (o instanceof A(int a, int b, int c, int d)) {}
    if (o
        instanceof
        A(int a, int b // c
        )) {}
    if (o
        instanceof
        A(
            int a, // c
            int b)) {}
    if (o
        instanceof
        A( // c
            int a,
            int b)) {}
    if (o
        instanceof
        A(
            // c
            int a,
            int b)) {}
    if (o
        instanceof
        A(int a, int b
        // c
        )) {}
    if (o instanceof A(/* c */ )) {}
    if (o
        instanceof
        A(
            int a // c
            ,
            int b)) {}
  }
}
