interface A {
    /** <a href="x" b='y' c=z d e = "f" g="h&amp;i"  j="{@code k}" l=""> */
    int a1 = 0;

    /** <a b=c/> <a b=c /> <a b = c> <a b= > <a a-b="c"> <a b="c"d> */
    int a2 = 0;

    /** <a
     * b="x
     * y" c
     * =
     * d> */
    int a3 = 0;
}
