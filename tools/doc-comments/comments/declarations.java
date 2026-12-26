interface A {
    /** <!DOCTYPE html> a <!doctype x> */
    int a1 = 0;

    /** a <!x> b <![CDATA[ c ]]> <?d?> */
    int a2 = 0;

    /** a <![CDATA[ c */
    int a3 = 0;
}
