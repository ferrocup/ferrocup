@interface M {
  int b()
      [] default {
    1, 2,
  };
}

@interface N {
  int a()[] default {,};

  int b()[] // c
      default {
    1, 2,
  };

  int c()[] default // c
      {
    1, 2,
  };
}

@interface O {
  int d( // c
      )
      [] default {
    1,
  };

  int b()
      [] default { // c
  ,};
}
