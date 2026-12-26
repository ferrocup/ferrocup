module a /* a */
.b { /* b */ /* c */

  requires a.b /* d */
  .c;
  exports a /* e */.b.c /* f */.d;
}
