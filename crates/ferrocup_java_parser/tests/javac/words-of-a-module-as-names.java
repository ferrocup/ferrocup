module module.open {
    requires transitive;
    requires transitive.a;
    requires transitive transitive;
    requires transitive transitive.b;
    requires static transitive;
    requires requires;
    requires transitive to;
    exports to;
    exports to to to;
    opens exports to opens, uses;
    uses uses;
    provides with with with;
}
