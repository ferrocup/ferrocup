class A {
    Object[] a = {
        switch (b) { default -> c; } + 1,
        1 + switch (b) { default -> c; },
        -switch (b) { default -> c; },
        (B) switch (b) { default -> c; },
        (int) switch (b) { default -> c; },
        (switch (b) { default -> c; }).d(),
        switch (b) { default -> c; } ? d : e,
        switch (b) { default -> c; } instanceof D,
        switch (b) { default -> c; } = d,
        b -> switch (c) { default -> d; },
        b(switch (c) { default -> d; }, e),
        switch (switch (b) { default -> c; }) { default -> d; },
        new B[switch (c) { default -> d; }],
    };
}
