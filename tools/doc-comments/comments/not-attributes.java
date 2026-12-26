interface A {
    /** <a href="x> */
    int a1 = 0;

    /** <a =b> */
    int a2 = 0;

    /** <a b='> */
    int a3 = 0;

    /** <a b:c="d"> */
    int a4 = 0;

    /** <a b="1" / > */
    int a5 = 0;

    /** <a b="&foo"> <a b="<c>"> */
    int a6 = 0;
}
