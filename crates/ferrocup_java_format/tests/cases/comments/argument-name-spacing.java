class ArgumentNameSpacing {
  void f() {
    write(/* numLocal = */ 1, /*stack=*/ 2, /* offset  =  */ 3, /*_x =*/ 4);
    write(/*	tabbed	=	*/ 1, /* int = */ 2, /* this = */ 3);
    write(/* rest... = */ values);
    write(/* broken =
        */ 1);
    write(/*
        lead = */ 2);
    write(/* two words = */ 1, /* a.b = */ 2, /* n[] = */ 3, /* 9 = */ 4);
    write(/*spaced ...=*/ 1, /* c == */ 2, /*= d */ 3, /* e */ 4, /* f = g */ 5);
  }

  @Retention(/* value = */ RUNTIME)
  void g(/* unused = */ int a) {}
}
