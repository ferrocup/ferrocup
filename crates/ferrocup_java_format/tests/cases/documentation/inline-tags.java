/**
 * A link can be broken, as here between the reference and the label: {@link java.util.List#get(int) the method}.
 * Its spaces   are   filled: {@linkplain   java.util.List#get(int)
 * a   label}, {@literal a   <b>}, {@systemProperty user.home} and {@docRoot}.
 * Code is as it was:
 *
 * {@code List<String> list = a < b ? c : d}, and <code>Set   s</code>.
 * {@snippet :
 *   int a   = 1;
 *
 *   int b;   // @highlight
 * }
 * Text after it.
 */
class InlineTags {
  /** {@inheritDoc} */
  int inherited;

  /** {@return the   value} */
  int value() {
    return 1;
  }
}
