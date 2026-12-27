/** A list of prices, with what was paid for each. */
@SuppressWarnings({"unchecked", "rawtypes"})
public final class Prices_N_<T extends Comparable<T>> extends Base_N_<T> implements Listed<T> {
    private static final int LIMIT_N_ = 4 * 1024;
    protected final java.util.Map<String, java.util.List<T>> byName = new java.util.HashMap<>();
    private int count, total[] = {1, 2, 3};

    // The first entry is the default.
    public Prices_N_(String name, int count) throws java.io.IOException {
        super(name);
        this.count = count > LIMIT_N_ ? LIMIT_N_ : count;
    }

    @Override
    public <R> R find_N_(String name, java.util.function.Function<? super T, ? extends R> change) {
        for (T price : byName.getOrDefault(name, java.util.Collections.emptyList())) {
            if (price == null || count <= 0) {
                continue;
            } else if (price.compareTo(first()) >= 0) {
                return change.apply(price);
            }
        }
        return null;
    }

    /* Prices are added one at a time. */
    synchronized int add_N_(T... prices) {
        int added = 0;
        try {
            while (added < prices.length && !isFull()) {
                total[added % total.length] += added++ * 2;
                byName.computeIfAbsent("price-" + added, key -> new java.util.ArrayList<>()).add(prices[added - 1]);
            }
        } catch (IllegalStateException | IllegalArgumentException e) {
            throw new RuntimeException("cannot add " + added, e);
        } finally {
            java.util.Arrays.sort(total);
        }
        switch (added) {
            case 0:
                return -1;
            default:
                Runnable log = () -> System.out.println(this.count);
                log.run();
        }
        return (int) Math.max(added, 1L) << 1;
    }
}

