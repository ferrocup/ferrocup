/** @deprecated Marks the module. */
@Deprecated
open module a.b {
  provides p.Service with q.One, p.Service.Two;
  uses p.Service; // used
  /** @deprecated Marks nothing. */
  exports p;

  requires transitive java.logging;
  uses java.sql.Driver;
  exports q to java.base, java.logging;
  requires static java.sql;
}
