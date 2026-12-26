class Blocks {
  void calls() {
    foo(x -> {
      a();
    });
    foo(() -> {
      a();
    });
    foo((x, y) -> {
      a();
    });
    foo((A x, B y) -> {
      a();
    });
    foo(
        a,
        b,
        x -> {
          a();
        });
    foo(
        x -> {
          a();
        },
        b);
    foo(x -> {});
    x =
        foo(x -> {
          a();
        });
    x =
        x -> {
          a();
        };
    A x =
        x -> {
          a();
        };
    x =
        y.foo(x -> {
          a();
        });
    x =
        y.z()
            .foo(x -> {
              a();
            });
    y.z()
        .foo(x -> {
          a();
        });
    y.z()
        .foo(x -> {
          a();
        })
        .c();
    y.z(
            x -> {
              a();
            })
        .foo(x -> {
          a();
        })
        .c();
    y.z(
            x -> {
              a();
            })
        .c();
    y.stream()
        .map(x -> {
          a();
        })
        .collect(b());
    y.stream()
        .map(x -> {
          a();
        });
    return foo(x -> {
      a();
    });
    return x -> {
      a();
    };
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
        cccccccccccccccccccccccccccccc -> {
          a();
        });
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
        cccccccccccccccccccc -> {
          a();
        });
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa()
        .bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(cccccccccccccccccccccccccccccc -> {
          a();
        });
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
        cccccccccccccccccccccccccccccc,
        dddddddddd -> {
          a();
        });
    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb(
        cccccccccc,
        dddddddddddddddddddddddddddddd -> {
          a();
        });
    new Foo(x -> {
      a();
    });
    new Foo(
        x -> {
          a();
        }) {};
    new Foo(
            x -> {
              a();
            })
        .b();
    foo(
        x -> {
          a();
        })[0]
        .b();
    this.foo(x -> {
      a();
    });
    this.foo(
            x -> {
              a();
            })
        .b();
    super(x -> {
      a();
    });
    foo(x ->
        b(y -> {
          a();
        }));
    foo(x ->
        y -> {
          a();
        });
    foo(
        (x -> {
          a();
        }));
    foo(
        (A)
            x -> {
              a();
            });
    foo(
        b(x -> {
          a();
        }));
    b(
        c(),
        d(x -> {
          a();
        }));
    x =
        b
            ? x -> {
              a();
            }
            : y -> {
              b();
            };
    x =
        b
            + foo(x -> {
              a();
            });
    if (foo(
        x -> {
          a();
        })) {}
    for (A b :
        foo(x -> {
          a();
        })) {}
  }

  void places() {
    Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb[]
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
            x -> {
              b();
            };
    Aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.Bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb[]
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa =
            foo(x -> {
              b();
            });
    foo(
            (x, y) -> {
              b();
            })
        .c(d);
    var a =
        (x, y) -> {
          b();
        };
    for (A a :
        b(x -> {
          c();
        })) {}
    try (A a =
            b(x -> {
              c();
            });
        var d =
            e(() -> {
              f();
            })) {}
    a =
        b
            ? x -> {
              c();
            }
            : y -> {
              d();
            };
    a =
        b
            ? foo(x -> {
              c();
            })
            : foo(y -> {
              d();
            });
    a =
        !foo(x -> {
          c();
        });
    a =
        (A)
            foo(x -> {
              c();
            });
    a =
        (foo(x -> {
          c();
        }));
    a +=
        foo(x -> {
          c();
        });
    a[
            foo(x -> {
              c();
            })] =
        1;
    return b
        && foo(x -> {
          c();
        });
    yield1(
        foo(x -> {
          c();
        }));
    throw foo(x -> {
      c();
    });
    foo(
        a,
        b(x -> {
          c();
        }));
    foo(
        a,
        b ->
            c(x -> {
              c();
            }));
    foo(
        switch (a) {
          case 1 ->
              x -> {
                b();
              };
          case 2 ->
              foo(x -> {
                b();
              });
          case 3 -> x -> b();
          default -> A::b;
        });
    while (foo(
        x ->
            cccccccccccccccccccccccccccccccccccccccc(
                dddddddddddddddddddddddddddddddddddddddd,
                eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee))) {}
    while (foo.b(
        x ->
            cccccccccccccccccccccccccccccccccccccccc(
                dddddddddddddddddddddddddddddddddddddddd,
                eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee))) {}
    while (foo(
        x -> {
          c();
        })) {}
    while (a
        && foo(x -> {
          c();
        })) {}
    while (foo.b(
        x -> {
          c();
        })) {}
    while (foo.b()
        .c(x -> {
          c();
        })) {}
    do {} while (foo(x -> {
      c();
    }));
    switch (foo(
        x -> {
          c();
        })) {
    }
    synchronized (
        foo(x -> {
          c();
        })) {
    }
    try (A a =
        foo(x -> {
          c();
        })) {}
    try (A a =
            foo(x -> {
              c();
            });
        B b = c) {}
    for (foo(
            x -> {
              c();
            });
        ; ) {}
    for (int i =
            foo(x -> {
              c();
            });
        ; ) {}
    for (;
        foo(x -> {
          c();
        }); ) {}
    for (;
        ;
        foo(x -> {
          c();
        })) {}
    for (;
        ;
        foo(x -> {
          c();
        }),
            b()) {}
    assert foo(x -> {
      c();
    })
        : foo(x -> {
          c();
        });
    throw foo(x -> {
      c();
    });
    x =
        (foo(x -> {
          c();
        }));
    x =
        !foo(x -> {
          c();
        });
    int[] a = {
      foo(x -> {
        c();
      })
    };
    int[] a = {
      foo(x -> {
        c();
      }),
      b
    };
    int
        a =
            foo(x -> {
              c();
            }),
        c = 2;
    switch (a) {
      case B b
          when foo(x -> {
            c();
          }) ->
          d();
      case C c ->
          foo(x -> {
            c();
          });
      case D d -> {
        foo(x -> {
          c();
        });
      }
    }
    x =
        switch (a) {
          case B b ->
              foo(x -> {
                c();
              });
          case C c ->
              x -> {
                c();
              };
          default ->
              a.b()
                  .foo(x -> {
                    c();
                  });
        };
  }
}
