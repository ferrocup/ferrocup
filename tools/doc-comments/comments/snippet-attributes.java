interface A {
    /** {@snippet lang="java" id='x' file=Foo.java region=r-1 :
     * a} */
    int a1 = 0;

    /** {@snippet file="A.java"} {@snippet} {@snippet a b=c} {@snippet a=
     * b
     * :
     * c} {@snippet a= :
     * d} */
    int a2 = 0;

    /** {@snippet a:b} {@snippet lang=a:b} {@snippet a+ :
     * b} {@snippet 1=a} */
    int a3 = 0;

    /** {@snippet lang="{@code x}" :
     * z} {@snippet a="x :
     * e} f */
    int a4 = 0;

    /** {@snippet lang="a
     * b" c :
     *
     * x
     *}
     */
    int a5 = 0;
}
