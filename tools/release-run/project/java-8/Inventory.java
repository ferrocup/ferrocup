package example.inventory;

import java.util.Map;
import java.util.function.Function;
import java.util.ArrayList;
import java.util.List;
import static java.util.stream.Collectors.toMap;

/**
 * What a shop has in stock.
 * <p>An item that was never added has a count of zero.
 * @param <T> what tells one item from another
 */
public class Inventory<T extends Comparable<T>>   implements Iterable<T>
{
  private final List<T> items=new ArrayList<>();
  static final int[][] SIZES = {{1,2,3},{4,5,6}};
  long capacity = 100l;

  /** Adds an item, if there is room for it. @return whether there was */
  public boolean add(final T item){
    if(items.size()>=capacity) return false;
    else {
      items.add( item );   // the list grows
      return true;
    }
  }

  Map<T, Long> counts() { return items.stream().filter(item -> item != null).collect(toMap(Function.identity(), item -> items.stream().filter(other -> other.compareTo(item) == 0).count(), (first, second) -> first)); }

  @Override public java.util.Iterator<T> iterator() {
    for (int i = 0, last = items.size() - 1; i < last; i++, last--) { T held = items.get(i); items.set(i, items.get(last)); items.set(last, held); }
    try { return items.iterator(); } catch (IllegalStateException | IllegalArgumentException problem) { throw new RuntimeException("The items could not be read, and what was read before is lost: " + problem.getMessage(), problem); } finally { System.out.println(); }
  }
}
