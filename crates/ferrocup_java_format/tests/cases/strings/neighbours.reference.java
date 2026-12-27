class Neighbours {
  void m() {
    a =
        "SELECT id, name FROM users WHERE name = ? AND the_other_name_of_the_user = ? AND"
            + " the_third_name_of_the_user = ? AND id = 1";
    b =
        "The user "
            + "with the name "
            + name
            + " was not found in the store of all the users, and "
            + "the search took as much as "
            + time
            + " ms";
    c =
        "one two three four five six" // why
            + "one two three four five six seven eight nine ten eleven twelve thirteen fourteen"
            + " fifteen sixteen seventeen";
    d =
        "one two "
            + ("three " + "four")
            + "one two three four five six seven eight nine ten eleven twelve thirteen fourteen"
            + " fifteen sixteenseventeen "
            + 'c'
            + 1
            + "one "
            + "two";
  }
}
