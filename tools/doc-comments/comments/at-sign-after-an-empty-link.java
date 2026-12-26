class AtSignAfterAnEmptyLink {
  /**
   * a {@link
   * } @return b
   */
  void link() {}

  /**
   * a {@linkplain

   * }
   */
  void plainLinkAtTheEnd() {}

  /**
   * a {@linkplain
   * } {@link
   * } @return b
   */
  void plainLink() {}

  /**
   * a {@link
   * }
   * @return b
   */
  void link(int lineAfterIt) {}

  /**
   * a {@value
   * } @return b
   */
  int value;
}
