module c {
  opens p;
  opens q to java.base;
  exports p;
  requires java.xml;
}
