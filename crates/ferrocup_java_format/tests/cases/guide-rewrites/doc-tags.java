/**
 * Block tags in another order than the guide's.
 *
 * @deprecated Use another   class.
 * @param <T> the type
 */
class DocTags<T> {
    /**
     * Each kind, twice.
     *
     * @deprecated Use {@link #other}.
     * @throws IllegalStateException when it is closed,
     *     <ul>
     *       <li>or never open
     *     </ul>
     * @return the count
     * @param second the second
     * @exception IllegalArgumentException when the first is negative
     * @param first the first
     */
    int kinds(int second, int first) {
        return first;
    }

    /**
     * One tag before them, and others after.
     *
     * @see #kinds
     * @return the count
     * @since 1.0
     * @param first the first
     * @hidden
     */
    int others(int first) {
        return first;
    }

    /**
     * In order.
     *
     * @param first the first
     * @return the count
     */
    int sorted(int first) {
        return first;
    }

    /**
     * A comment that cannot be laid out:<br>@see is a word here.
     *
     * @return the count
     * @param first the first
     */
    int moved(int first) {
        return first;
    }

    // @formatter:off
    /**
     * In a region.
     *
     * @return the count
     * @param first the first
     */
    int region(int first) {
        return first;
    }
    // @formatter:on
}
