/// Before a package
/// on two lines.
package p;

/// Before an import
/// on two lines.
import java.util.List;

/// The first of two
/// on two lines.

/// Before a class
/// on two lines.
class Places {
  /// Before an annotation
  /// on two lines.
  @Deprecated
  /// Before a modifier
  /// on two lines.
  public List<String> a;

  void b() {
    /// Before a statement
    /// on two lines.
    a = null;

    /// Before a local class
    /// on two lines.
    class C {}
    /// At the end
    /// of a block.
  }

  /// At the end
  /// of a class.
}

enum D {
  /// Before a constant
  /// on two lines.
  E
}
