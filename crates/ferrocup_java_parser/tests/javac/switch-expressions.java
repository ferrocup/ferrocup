class A {
    Object[] a = {
        switch (b) { default -> c; },
        switch (b) { case 1 -> 2; case 3, 4 -> { yield 5; } default -> throw c; },
        switch (b) { case 1: yield 2; default: c(); yield d; },
        switch (b) { },
        switch (b) { default -> { } },
        switch (b) { default -> c = d; },
        switch (b) { default -> c ? d : e; },
        switch (b) { default -> c -> d; },
        switch (b) { default -> c::d; },
        switch (b) { default -> switch (c) { default -> d; }; },
    };
}
