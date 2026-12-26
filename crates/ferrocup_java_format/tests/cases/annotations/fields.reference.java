class A {
  int a;
  @B int b;
  @B int c;
  @B @C private int d;
  private @B(1) int e;

  @B(1)
  int f;

  @B(1)
  int g;

  int h;

  @B
  private @C(1) int i;

  int j;
  @B(1)
  int k, l;
  int m;

  @B(1)
  int n;

  int o;
  @B
  int ppppppppppppppppppppppppppppppppppppppppppppppp,
      qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq;
  int r;

  // s
  @B
  int tttttttttttttttttttttttttttttttttttttttttttttttt =
      "uuuuuuuuuuuuuuuuuuuuuuuuuuuuuuuuuuuuuuuuuuu";

  // v
  int w;

  @B
  int xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx =
      "yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy";

  int z;

  /* a */ @B
  int xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx = "yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy";

  int b;

  @Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb @Cccccccccccccccccccccccccccccccc @Dddddddddddddddddddddd
  int c;

  int d;

  @Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
  @Cccccccccccccccccccccccccccccccc
  @Ddddddddddddddddddddddddddddd
  int c;

  int e;
  @B // f
  int g;
  int h;

  @B // i
  @C
  int j;

  int k;

  @B
  int l // m
      ;

  int n;

  /* o
   * p */ @B
  int qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq = "rrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrr";

  int s;
  /* t
  u */ @ /* v */B int w;
  int x;
}
