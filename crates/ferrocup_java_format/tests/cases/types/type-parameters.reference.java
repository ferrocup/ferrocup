class A<B extends Comparable<B> & Cloneable, @C D> {
  <E, F extends E> void g() {}
}

class A<
    Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
    Ccccccccccccccccccccccccccccccccccccccccc,
    Ddddddd> {}

class A<
    Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
    Ccccccccccccccccccccccccccccccc,
    Ddddddd> {}

class A<
    B extends
        Ccccccccccccccccccccccccccc & Dddddddddddddddddddddddddd & Eeeeeeeeeeeeeeeeeeeeeeeee & F
            & Ggggggggggggggggggggggggggggggggggggggggggg
            & Hhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhh> {}
