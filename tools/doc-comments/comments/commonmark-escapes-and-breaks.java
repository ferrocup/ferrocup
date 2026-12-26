interface A {
    /// \!\"\#\$\%\&\'\(\)\*\+\,\-\.\/\:\;\<\=\>\?\@\[\\\]\^\_\`\{\|\}\~ b
    int a1 = 0;

    /// \a\1\é\ 
    int a2 = 0;

    /// \\*a*
    int a3 = 0;

    /// a\
    /// b
    int a4 = 0;

    /// a\\
    /// b
    int a5 = 0;

    /// a\\ 
    /// b
    int a6 = 0;

    /// a  
    /// b
    int a7 = 0;

    /// a 
    /// b
    int a8 = 0;

    /// a     
    ///      b
    int a9 = 0;

    /// a	 
    /// b
    int a10 = 0;

    /// a  
    int a11 = 0;

    /// # a  
    /// b
    int a12 = 0;

    /// a  
    ///
    /// b
    int a13 = 0;

    /// *a  
    /// b*
    int a14 = 0;

    /// > a  
    /// > b
    int a15 = 0;

    /// > a\
    /// > b
    int a16 = 0;

    /// &amp; &a1; &nosuch; &amp &; &1a; & amp;
    int a17 = 0;

    /// &#1; &#1234567; &#12345678; &#; &#a;
    int a18 = 0;

    /// &#x1; &#Xabcdef; &#xabcdef1; &#x; &#xg;
    int a19 = 0;

    /// \&amp; &amp\; b
    int a20 = 0;

    /// &{@code a};
    int a21 = 0;
}
