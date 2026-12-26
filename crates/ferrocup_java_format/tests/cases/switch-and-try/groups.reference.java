class Groups {
  void labels() {
    switch (a) {
    }
    switch (a) {
      case 1:
    }
    switch (a) {
      case 1:
        b();

        c();

      case 2:
      case 3:
      case 4, 5:
        d();
        break;

      default:
        {
          e();
        }
      case 6:
        {
          b();
        }
        break;
      case 7:
        {
          b();
        }

        {
          c();
        }
    }
  }

  void patterns() {
    switch (a) {
      case null:
        b();
      case "a":
      case A.B:
        switch (c) {
          default:
            d();
        }
    }
  }
}
