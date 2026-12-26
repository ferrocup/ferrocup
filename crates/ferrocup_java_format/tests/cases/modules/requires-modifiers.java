module a {
  requires static transitive b;
  requires transitive static c;
  requires static /* d */ transitive /* e */ f;
  requires static // g
      transitive h;
  requires static i;
}
