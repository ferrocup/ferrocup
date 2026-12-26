interface A {
    /// <div>
    /// *a*
    ///
    /// *b*
    int a1 = 0;

    /// <DIV
    /// id="a">
    /// b
    int a2 = 0;

    /// </div>a
    int a3 = 0;

    /// <div/>a
    int a4 = 0;

    /// <div/a
    int a5 = 0;

    /// <divs>
    /// a
    int a6 = 0;

    /// <search>*a*
    int a7 = 0;

    /// <x>
    /// *a*
    int a8 = 0;

    /// </x>  
    /// *a*
    int a9 = 0;

    /// <x>*a*
    int a10 = 0;

    /// <x a='b
    /// c'>
    int a11 = 0;

    /// a
    /// <x>
    int a12 = 0;

    /// a
    /// <div>
    int a13 = 0;

    /// <pre>
    ///
    /// *a*</pre>*b*
    /// *c*
    int a14 = 0;

    /// <style
    ///
    /// *a*
    /// </STYLE>
    /// *b*
    int a15 = 0;

    /// <textarea>
    ///
    /// </pre>
    /// *b*
    int a16 = 0;

    /// </pre>*a*
    int a17 = 0;

    /// </pre>
    /// *a*
    int a18 = 0;

    /// <!-- a
    ///
    /// b --> *c*
    /// *d*
    int a19 = 0;

    /// <!---->*a*
    /// *b*
    int a20 = 0;

    /// a
    /// <!-- b
    int a21 = 0;

    /// <?a
    ///
    /// b?>*c*
    /// *d*
    int a22 = 0;

    /// <!A
    ///
    /// b>*c*
    /// *d*
    int a23 = 0;

    /// <![CDATA[
    ///
    /// *a*]]>*b*
    /// *c*
    int a24 = 0;

    /// <!-a
    int a25 = 0;

    ///   <div>
    /// a
    int a26 = 0;

    /// .
    ///
    ///     <div>
    int a27 = 0;

    /// <h1>a
    /// <h7>b
    int a28 = 0;

    /// <div>
    ///
    ///
    /// a
    int a29 = 0;
}
