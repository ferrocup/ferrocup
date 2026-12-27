@interface Text {
  String value() default """
            of an annotation
          """;
}

@Text("""
of a class
  at the margin
""")
class TextBlocks {
  static final String CONSTANT = """
		tabs
			further in
		""";
  static final String MIXED = """
		tabs
        spaces
      """;
  String ends = """
      one
        two   """;
  String deeper = """
      one   
             """, shallower = """
          one

        	
          two 	
    """;
  String escapes = """
    \s one\s  
    two \
    \"\"\" three \t\n \\
    \101\0 \u0041 \u0020
    \\""";
  String endsInBackslash = """
      one\\""", continued = """
      one \
      """, empty = """
      """, emptyAtMargin = """
""";
  String escapedSpace = """
    \u0020 one
      two
    """;
  String spaces = """
     one
     two 
     """;

  String besideAString = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen and some more of them" + """
    fifteen sixteen
    """ + "seventeen";

  String method(int a) {
    switch (CONSTANT) {
      case """
        a
          b
        """:
        return """
              returned
            """;
      default:
        return """
              returned %s
                """.formatted(a) + """
          and
       more""";
    }
  }
}
