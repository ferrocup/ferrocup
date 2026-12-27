class Cut {
  String a =
      "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen"
          + " sixteen seventeen";
  String b =
      "one two three four five six seven eight nine ten eleven twelve      thirteen fourteen"
          + " fifteen sixteen seventeen";
  String c =
      "one\ttwo\tthree\tfour\tfive\tsix\tseven\teight\tnine\tten\televen\ttwelve\tthirteen"
          + "\tfourteen\tfifteen";
  String d =
      "one,two,three,four,five,six,seven,eight,nine,ten,eleven,twelve,thirteen,fourteen,fifteen,sixteen,seven";
  String e =
      "short"
          + " https://example.com/a/very/long/address/without/any/space/in/it/that/does/not/fit/on/the/line";
  String f =
      "a b https://example.com/a/very/long/address/without/any/space/in/it/that/does/not/fit/on/the/line";
  String g =
      "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen"
          + " sixteen\fseven\ste\"en \\ end";
  String h =
      "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen"
          + " sixteen\u0020seventeen eighteen";
}
