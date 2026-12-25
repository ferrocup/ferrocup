class A { { B b = switch (c) { default -> d; }; b = switch (c) { default -> d; }; return switch (c) { default -> d; }; b(switch (c) { default: yield d; }); } }
