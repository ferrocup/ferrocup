class module { open requires; module exports(opens to) { with = uses; transitive.provides(); return module; } }
