import a.b.C;

/** doc */
@Deprecated
@C(x = 1)
open module a.b.c {
  requires java.base;
  requires transitive a.b;
  requires static c.d;
  requires e;

  exports a.b;
  exports c.d to
      e.f;
  exports g.h to
      i.j,
      k.l;

  opens a.b;
  opens c.d to
      e.f,
      g.h;

  uses a.B;
  uses a.C;

  provides a.B with
      c.D;
  provides a.C with
      e.F,
      g.H;

  requires x.y;
}
