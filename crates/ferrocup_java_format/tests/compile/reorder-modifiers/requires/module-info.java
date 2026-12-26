/** @deprecated */
module p {
  requires static transitive java.sql;
  requires static /* a */ transitive java.xml;
  requires transitive static java.logging;
  requires static java.net.http;

  exports p;
}
