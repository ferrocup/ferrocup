public sealed abstract class A permits B, c.D {}
non-sealed class B extends A {}
@E sealed @F interface G<T> extends H permits I {}
strictfp non-sealed @interface J {}
sealed enum K {}
class L { sealed @M record N() {} }
