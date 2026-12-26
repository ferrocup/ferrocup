@A
// a
@B /* b */
module /* c */ a.b /* d */ { /* e */
  // f

  requires a; // g
  // h
  requires b; /* i */

  // j

  requires /* k */ c;
  /** l */
  requires d;
  requires e;

  /* m */ exports f;
  // n
  exports g /* o */ to /* p */
      h /* q */, // r
      i; // s
}
// t
