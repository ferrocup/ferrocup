enum SeveralLines
    implements
        Bbbbbbbbbbbbbbb, Cccccccccccccccccccccccccccc, Ddddddddddddd, /* e
                                                                       * f */ Eeeeeeeeeeeeeeeeeeeee {
  A
}

enum BlockComment
    implements
        Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb,
        Ccccccccccccccccccccccccccccc, /* c */
        Ddddddddddddddddddddd,
        Eeeeeeeeeeeeeeeeeeeeeee {
  A
}

enum LineComment
    implements
        Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, Ccccccccccccccccccccccccccccc, // c
        Ddddddddddddddddddddd, Eeeeeeeeeeeeeeeeeeeeeee {
  A
}

enum CommentBefore
    implements /* b */
        Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, Ccccccccccccccccccccccccccccc,
        Ddddddddddddddddddddd, Eeeeeeeeeeeeeeeeeeeeeee {
  A
}

enum Fits implements B, /* c */ D {
  A
}
