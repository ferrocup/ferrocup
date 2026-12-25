class A { { switch (a) { case B _ -> c(); case B _, C _ -> d(); case B(_) -> c(); case B(_, C _, var _) -> d(); case B(C(_)) -> d(); case _ when b -> c(); case _, B b -> c(); case _, b -> c(); } } }
