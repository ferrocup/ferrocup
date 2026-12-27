package a;

import q.Inherited;
import q.Outer;
import q.Owner;
import q.Parameter;
import q.Thrown;
import q.Value;

/**
 * Plain, {@code Code}, <code>Element</code>, {@literal Literal} and {@index Index}.
 *
 * <p>{@link Owner#Member(Parameter, Outer.Second) Label} and {@value Value#A}.
 *
 * @param <T> the Plain type
 * @author Author
 */
class DocCommentReferences<T> {
  /**
   * One that takes a type in {@inheritDoc Inherited}.
   *
   * @throws Thrown when a Label is wrong
   */
  void method() {}
}
