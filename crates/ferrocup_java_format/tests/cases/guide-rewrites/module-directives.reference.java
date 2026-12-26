module a {
  // head

  // p
  provides b.C with
      d.E; // p, trailing

  uses b.C;

  /* o */
  opens b to
      c; /* o, trailing */

  requires z;

  /** x */
  exports b;

  // y, after an empty line

  // y
  requires static y;

  exports c;

// end
}
