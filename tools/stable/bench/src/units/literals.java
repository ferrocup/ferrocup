class Literals_N_ {
    String plain = "a string of ordinary words, long enough to be worth a loop of its own";
    String escaped = "tab\t, line\n, quote\", backslash\\, octal\101\7, \b\f\r\s and '";
    String[] short_ = {"", "a", "\0", "\"", "one", "two", "three"};
    String block = """
        <html>
          <body class="wide">
            <p>A "text" block has quotes, \t escapes and \
            a line that goes on.</p>   \s
          </body>
        </html>
        """;
    String query = """
        SELECT name, price FROM prices
        WHERE price > 10 AND name <> 'none'\n""";
    char[] letters = {'a', 'Z', '\'', '\\', '\n', '\60', '"', ' '};
    int[] integers = {0, 7, 42, 1_000_000, 2147483647, 0x7fff_ffff, 0XCAFE, 0b1010_1010, 0B1, 0777, 0_17};
    long[] longs = {0L, 9223372036854775807L, 0xFFFF_FFFF_FFFF_FFFFL, 0b11L, 0777L, 12l};
    double[] doubles = {0.0, 1., .5, 3.141_592_653, 1e10, 1.5E-7, 6.022e+23, 2d, 1D, 0x1.8p3, 0x.8P-2, 0xap0};
    float[] floats = {0f, 1.5f, .25F, 1e3f, 3.402_823_5e38F, 0x1p-3f};
    boolean[] others = {true, false, null == null};
}

