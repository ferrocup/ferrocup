interface A {
    /** <a b="{@code c} &amp; &d {@link A "e" f} <g> >"> <a b={@code c}d&amp;> */
    int a1 = 0;

    /** <a b=c/d> <a b=/> <a b=c=d> <a b=c"d"> <a b=`c`> <a b="{@@c"> */
    int a2 = 0;

    /** <a b="
     * @@c"> <a b="@c" d='"' é=ü> */
    int a3 = 0;
}
