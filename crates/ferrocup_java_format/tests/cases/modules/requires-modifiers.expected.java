module a {
  requires transitive static b;
  requires transitive static c;
  requires transitive /* d */ static /* e */ f;
  requires transitive // g
      static h;
  requires static i;
}
