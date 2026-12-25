public enum A implements B, C {
    @D E,
    F(1, g),
    H(),
    I() {},
    J(2) { class K {} },
    L { ; },
    ;
    class M {}
}

enum N {}
enum O { , }
enum P { , ; }
enum Q { ; ; }
enum var { record, yield, sealed, permits }
