class Regions {
  void m() {
    call(
        "one two three four five six seven eight nine ten eleven twelve" /* @formatter:off */,
        a,
        b);
    // @formatter:on
    call(
        "one two three four five six seven eight nine ten "
            + /* @formatter:off */ "eleven   "
            + "twelve thirteen fourteen fifteen sixteen seventeen" /* @formatter:on */
            + "one two three four five six seven eight nine ten eleven twelve thirteen fourteen"
            + " fifteen sixteen");
  }
}
