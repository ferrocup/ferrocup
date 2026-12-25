class A { { switch (a) { case B<?> c -> d(); case B<C, ?> d -> e(); case B<@C ?> d -> e(); case B<? extends C> d -> e(); case B(C<?> d) -> e(); } } }
