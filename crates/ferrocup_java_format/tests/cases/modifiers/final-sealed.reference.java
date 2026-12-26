sealed final class A permits B {}

non-sealed final class B extends A {}

sealed final class C permits D {}
