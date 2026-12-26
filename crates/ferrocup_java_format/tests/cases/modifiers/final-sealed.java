sealed final class A permits B {}

non-sealed final class B extends A {}

final sealed class C permits D {}
