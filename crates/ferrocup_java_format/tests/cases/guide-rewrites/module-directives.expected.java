module a {
  // head

  requires z;

  // y, after an empty line

  // y
  requires static y;

  /** x */
  exports b;
  exports c;

  /* o */
  opens b to
      c; /* o, trailing */

  uses b.C;

  // p
  provides b.C with
      d.E; // p, trailing

  // end
}
