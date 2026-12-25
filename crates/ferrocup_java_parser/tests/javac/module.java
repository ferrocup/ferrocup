module a.b {
    requires b;
    requires transitive c.d;
    requires static e;
    requires static transitive f;
    requires transitive static g;
    exports h;
    exports i.j to k, l.m;
    opens n;
    opens o.p to q, r.s;
    uses t.U;
    provides v.W with x.Y, Z;
}

// The end.
