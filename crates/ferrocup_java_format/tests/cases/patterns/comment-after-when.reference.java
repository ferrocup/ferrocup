class A {
  void a(Object o) {
    switch (o) {
      case A a when // c
          b ->
          d();
    }
  }
}

class B {
  void b() {
    switch (o) {
      case A a when // c
          /* b */ b ->
          d();
      case A a when
          /* b */
          b ->
          d();
    }
  }
}
