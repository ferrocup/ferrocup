class Moved {
    /**
     * A   tag that has no end: {@code a
     * b.
     */
    int unclosedTag;

    /**
     * Preformatted   text that has no end:
     * <pre>
     *   a
     */
    int unclosedElement;

    /**
     * A   word that would be a tag at the start of a line:<br>@return
     */
    int word;

    /**
     * Text<!-- a   comment -->text.
     */
    int beside;

    /**
     * <p>A   paragraph.</p> Text
     * right after it.
     */
    int end;

    /**
     * @throws IOException:   when it fails
     *
     *     <p>Use it like this:
     *     <pre>
     *   int   a;
     * </pre>
     */
    void wrongTag() {}
}
