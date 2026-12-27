/// # Trips of one day
///
/// Keeps the trips of a **day**, in the order in which they _started_. A trip that is
/// `open` has no end yet, and [Trip_N_#end()] says so. See [the longer text][Trips_N_] or
/// <https://example.com/trips> for more.
///
/// ## What is refused
///
/// - a trip that ends before it starts,
/// - a trip of another day:
///   1. one that started before midnight,
///   2. one that has *not* started.
///
/// ```java
/// var trips = new Trips_N_();
/// trips.add(new Trip_N_("harbor", 3)); // no `Markdown` in here
/// ```
///
/// | Place  | Trips | Longest |
/// | ------ | ----: | :-----: |
/// | harbor |     3 | 1 hour  |
/// | market |    12 | \| none |
///
/// > A trip is never changed. It is &quot;closed&quot; once.
///
/// @param <T> what a trip carries, such as [String]
/// @see Trip_N_
/// @since 23
class Trips_N_<T> {
    /// The number of trips, which is {@code 0} at first.
    int count;

    /// Adds a trip at the end, unless it is ![refused](refused.png "a sign").
    ///
    /// The place is looked up in [java.util.Map#get(Object)], and a place that is not known is
    /// added with {@linkplain #count the next number}.\
    /// Nothing else changes.
    ///
    /// @param trip the trip, which may still be `open`
    /// @return whether it was added, and not **refused**
    /// @throws IllegalArgumentException when the trip is of another day,
    ///         as [above](#what-is-refused) says
    boolean add(T trip) {
        return count++ >= 0;
    }

    /// Closes the last trip.
    /// ***
    /// <div class="note">It stays in the list.</div>
    void close() {}
}

