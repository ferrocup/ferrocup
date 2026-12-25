class A { { yield b -> c; yield (b) -> c; yield (b, c) -> d; yield () -> b; yield (int b, int c) -> d; yield (B<C, D> b) -> c; yield b::c; yield B<C>::d; yield B[]::new; } }
