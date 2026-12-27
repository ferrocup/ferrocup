/*
 * This block says at some length what the type below is for. It has lines of ordinary words, which
 * end where a person would end them, and it has * a few * stars and a / slash or two.
 *
 * It goes on for a second paragraph, because a comment at the top of a type often does.
 */
/**
 * Keeps the readings of one sensor. A reading is a number and the moment it was taken.
 *
 * <p>The readings are in the order of their moments. See {@link Reading_N_#moment()} for how a
 * moment is written, and {@code readings.add(1, null)} for what is refused:
 *
 * <pre>{@code
 * Readings_N_ readings = new Readings_N_();
 * readings.add(1, Moment.now());
 * }</pre>
 *
 * <ul>
 *   <li>A reading is never changed.
 *   <li>A reading that is <em>too old</em> is dropped &amp; counted.
 * </ul>
 *
 * @param <T> what a reading holds
 * @see Reading_N_
 * @since 1.4
 */
class Readings_N_<T> {
    // A run of line comments says why the next field is there. It is the number of readings that were
    // dropped, and it only grows. It is not the number of those that are kept, which the list itself
    // knows: https://example.com/readings has the reason.
    int dropped; // It starts at zero.

    /**
     * Adds a reading at the end.
     *
     * @param value the number that was read, which may be negative
     * @param moment when it was read, or {@code null} for now
     * @return whether it was kept, and not {@linkplain #dropped dropped}
     * @throws IllegalArgumentException when {@code moment} is before the last one
     * @deprecated Use {@link #addAll(java.util.List)}, which looks at the moments once.
     */
    boolean add(int value, /* may be null */ T moment) {
        /* Nothing is kept yet. */
        return false; /* TODO: keep it. */
    }

    ////////////////////////////////////////////////////////////////////////////////
    // Private parts
    ////////////////////////////////////////////////////////////////////////////////

    /** {@inheritDoc} */
    public void close() {}
}

