class Chains {
  void chains() {
    foo.b(x -> cccccccccccccccccccccccccccccccccccccccc(dddddddddddddddddddddddddddddddddddddddd))
        .c();
    a.stream(
            x -> cccccccccccccccccccccccccccccccccccccccc(dddddddddddddddddddddddddddddddddddddddd))
        .c();
    a.stream(x ->
            cccccccccccccccccccccccccccccccccccccccc(
                dddddddddddddddddddddddddddddddddddddddd, eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee))
        .c();
    a.stream(x ->
        cccccccccccccccccccccccccccccccccccccccc(
            dddddddddddddddddddddddddddddddddddddddd, eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee));
    a.stream(x -> {
      b();
    });
    a.stream(
            x -> {
              b();
            })
        .c();
    a.b().stream(
            x -> {
              b();
            })
        .c();
    A.b(
            x -> {
              b();
            })
        .c();
    A.b(x -> cccccccccccccccccccccccccccccccccccccccc(dddddddddddddddddddddddddddddddddddddddd))
        .c();
    A.b(x ->
            cccccccccccccccccccccccccccccccccccccccc(
                dddddddddddddddddddddddddddddddddddddddd, eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee))
        .c();
    A.b(x ->
            cccccccccccccccccccccccccccccccccccccccc(
                dddddddddddddddddddddddddddddddddddddddd, eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee))
        .c()
        .d();
    A.b(
            x -> {
              c();
            })
        .c()
        .d();
    A.B.b(x -> {
      c();
    });
    A.B.b(
            x -> {
              c();
            })
        .d();
    a.b.c(x -> {
      c();
    });
    x =
        a.b.c(
                x -> {
                  c();
                })
            .d;
    x =
        a.b.c(x ->
                cccccccccccccccccccccccccccccccccccccccc(
                    dddddddddddddddddddddddddddddddddddddddd,
                    eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee))
            .d;
    when(x ->
            cccccccccccccccccccccccccccccccccccccccc(
                dddddddddddddddddddddddddddddddddddddddd, eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee))
        .d();
    when(
            x -> {
              b();
            })
        .d();
    when(
            x -> {
              b();
            })
        .d()
        .e();
    whenn(
            x -> {
              b();
            })
        .d()
        .e();
    whenn(x ->
            cccccccccccccccccccccccccccccccccccccccc(
                dddddddddddddddddddddddddddddddddddddddd, eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee))
        .d()
        .e();
    whenn(x ->
            cccccccccccccccccccccccccccccccccccccccc(
                dddddddddddddddddddddddddddddddddddddddd, eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee))
        .d(y -> {
          c();
        })
        .e();
    new A(x ->
        cccccccccccccccccccccccccccccccccccccccc(
            dddddddddddddddddddddddddddddddddddddddd, eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee));
    new A(x ->
        cccccccccccccccccccccccccccccccccccccccc(
            dddddddddddddddddddddddddddddddddddddddd, eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee))
        .b();
    new A(x ->
        cccccccccccccccccccccccccccccccccccccccc(
            dddddddddddddddddddddddddddddddddddddddd, eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee)) {
      int b;
    };
    new A(x -> cccccccccccccccccccccccccccccccccccccccc(dddddddddddddddddddddddddddddddddddddddd))
        .b();
    new A(x -> cccccccccccccccccccccccccccccccccccccccc(dddddddddddddddddddddddddddddddddddddddd)) {
      int b;
    };
    new A(x -> {}) {
      int b;
    };
    a
    .new A(x -> {
      b();
    });
    a
        .new A(
            x -> {
              b();
            })
        .c();
    a.b()
    .new A(x -> {
      b();
    });
    a.b()
    .new A(x ->
        cccccccccccccccccccccccccccccccccccccccc(
            dddddddddddddddddddddddddddddddddddddddd, eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee));
    ((A) b)
        .c(x -> {
          b();
        });
    ((A) b)
        .c(x -> {
          b();
        })
        .d();
    "a"
        .c(x -> {
          b();
        });
    "a"
        .c(x -> {
          b();
        })
        .d();
    a[1].c(x -> {
      b();
    });
    a.b[1].c(x -> {
      b();
    });
    x =
        a.b(x -> {
          b();
        })[1];
    x =
        a.b(
                x -> {
                  b();
                })[1]
            .c;
    x =
        a.b(
                x -> {
                  b();
                })[cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc]
            .c;
    x =
        a[
            b(x -> {
              b();
            })];
    x[a] =
        b(x -> {
          b();
        });
    x =
        a.b(x -> {
          b();
        })
            ::c;
    x =
        a.b()
                .c(x -> {
                  b();
                })
            ::c;
    new A() {
      int x;
    }.b(y -> {
      c();
    });
    new A() {
      int x;
    }.b(
            y -> {
              c();
            })
        .d();
    new A() {
      int x;
    }.b(
            y -> {
              c();
            })
        .d()
        .e();
    a.<B>c(y -> {
      c();
    });
    a.<Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, Cccccccccccccccccccccccccccccccccccccccc>d(y -> {
      c();
    });
  }

  void conditions() {
    if (users
        .map(user -> {
          return user.name();
        })
        .stream()
        .anyMatch(name -> name.equals(expected))) {}
    if (users
        .map(user -> {
          return user.name();
        })
        .stream()
        .b()) {}
    if (users
        .map(user -> {
          return user.name();
        })
        .stream()) {}
    if (users
        .map(user -> {
          return user.name();
        })
        .b()) {}
    if (users
        .map(user -> {
          return user.name();
        })
        .b()
        .stream()
        .c()) {}
    if (users
        .a()
        .map(user -> {
          return user.name();
        })
        .stream()
        .b()) {}
    if (map(
            user -> {
              return user.name();
            })
        .stream()
        .b()) {}
    if (users
        .map(user -> {
          return user.name();
        })
        .toBuilder()
        .stream()
        .b()) {}
    if (users
        .map(user ->
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
                .ccccccccccccccccccccccccccccccccccccccc())
        .stream()
        .b()) {}
    while (users
        .map(user -> {
          return user.name();
        })
        .stream()
        .b()) {}
    x =
        users
            .map(user -> {
              return user.name();
            })
            .stream()
            .b();
    x =
        users
            .map(user -> {
              return user.name();
            })
            .stream();
  }

  void fields() {
    this.valueConfigBuilder.builderContextttttttttttttttt.userrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrr
        .sessionItem.map((ListRequest payment) -> {
          foo();
        });
    this.valueConfigBuilder.builderContextttttttttttttttt.userrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrr
        .sessionItem.map((ListRequest payment) ->
            bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.cccccccccccccccccccc(ddddddddddddddddddd));
    if (a
        && this.valueConfigBuilder.builderContextttttttttttttttt
            .userrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrr.map(payment -> {
              foo();
            })) {}
    return a
        && this.valueConfigBuilder.builderContextttttttttttttttt
            .userrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrr.map(payment -> {
              foo();
            });
    x =
        a
            && this.valueConfigBuilder.builderContextttttttttttttttt
                .userrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrrr.map(payment -> {
                  foo();
                });
  }
}
