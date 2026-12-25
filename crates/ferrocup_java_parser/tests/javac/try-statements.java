class A {
    {
        try {} finally { ; } try {} catch (A a) { ; } catch (final B | @C D.E b) {} finally {}
        try (A c = d) {} try (A e = f; final G g[] = {} ; ) {} catch (int h) {}
        try {} catch (A[] | B i @J []) {} catch (A<B> k[]) {}
    }
}
