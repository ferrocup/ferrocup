/** class */
@Deprecated
public class A</** type parameter */ T> {
    /** field */
    int a, b;
    /** hidden */
    /** nearer */
    // and more
    /* and more */
    int c;
    int d; /** beside d */
    int e;
    /** constructor */
    A() {}
    public /** after a modifier */ void f() {}
    @Deprecated /** after an annotation */ void g() {}
    /** before a type parameter */
    <X> void h(/** parameter */ int i) {
        /** local variable */
        int j = 0;
        /** local class */
        final class B {}
        /** statement */
        j++;
        Object k = new Object() {
            /** field of an anonymous class */
            int l;
        };
    }
    /** initializer */
    static {}
    /** semicolon */ ;
    void m() {}
    /***/
    void n() {}
    /** */
    void o() {}
    /** the end */
}
/** interface */
interface C {
    /** method */
    void p();
}
/** enum */
enum D {
    /** constant */
    Q,
    /** constant with a body */
    @Deprecated R() {
        /** method */
        void s() {}
    };
    /** field */
    static int t;
}
/** annotation interface */
@interface E {
    /** element */
    int u() default 1;
}
/** the end of the file */
