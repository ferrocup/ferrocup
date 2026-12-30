class LiteralEnds {
  String spaceStays =
      "aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa"
          + " aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa cccccccccc "
          + "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd";
  String noSpace =
      "aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa"
          + " aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa cccccccccc"
          + "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd";
  String spaceMoves =
      "aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
          + " ccccccccccccccccc tail";
  String lineEnds =
      "aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa"
          + " aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa x\n"
          + "\n"
          + "end";
  String returnAndFeed =
      "aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa"
          + " aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa x\r"
          + "\n"
          + "end";
  String afterEmpty =
      "aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa"
          + " aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa x\n"
          + "\n"
          + "end";
  String together =
      "aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa"
          + " aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa x\n\n"
          + "end";
  String joined =
      "aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa"
          + " aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa cccccc ddddddeeeeee ffff";
  String shortBefore =
      "aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa"
          + " aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaaab"
          + "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
  String nextHasSpace =
      "aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa"
          + " aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa cccccccccc"
          + " dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd ee";
  String nextEndsLine =
      "aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa"
          + " aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa cccccccccc"
          + " dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd\n"
          + "ee";
  String nextStartsSpace =
      "aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa"
          + " aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa cccccccccc"
          + " dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd ee";
  String afterNothing =
      "aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa"
          + " aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa cccccccccc"
          + "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd ee";
  String onlyLineEnd =
      "aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa"
          + " aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa cccccccccccccccccccccccc\n"
          + "end";
  String tabNext =
      "aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa"
          + " aaaaaaaaaaaaaaaaaa aaaaaaaaaaaaaaaaaa ccccccccccccccccccccdddd\teeeeend";
}
