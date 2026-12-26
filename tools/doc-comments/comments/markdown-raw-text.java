class A {
    /// A &amp; b &nope and <b>c</b> <d <!-- e --> <![CDATA[ f ]]>.
    int f0;

    /// > not a tag
    int f1;

    /// [String] and [the length][String#length()] and [t](http://example.com).
    int f2;

    /// *a* __b__ ~~c~~ ![d](e) <http://example.com>
    int f3;

    /// | a | b |
    /// |---|---|
    /// | {@code c} | `{@code d}` |
    int f4;

    /// [a]: b
    /// [c]: <d> "e {@code f}"
    int f5;
}
