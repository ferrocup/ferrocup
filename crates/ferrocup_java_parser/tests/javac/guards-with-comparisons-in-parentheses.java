class A { { switch (a) { case B b when (c < d ? e > f ? g : h : i) -> j(); case B b when (c < d & e > f && g) -> h(); case B b when (c < d ? e > f : g): h(); } } }
