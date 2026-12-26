package a.b;

import static q.S.used;
import static q.S.unused;
import static q.S.Element;
import static q.S.CONSTANT;
import module q.m;
import java.lang.*;
import java.util.*;
import a.b.*;
import a.b.Own;
import a.b.c.NotOwn;
import q.Declared;
import q.Field;
import q.Variable;
import q.Parameter;
import q.Label;
import q.AfterDot;
import q.AfterColons;
import q.TypeArgument;
import q.Qualifier;
import q.Annotation;
import q.InnerAnnotation;
import q.InComment;
import q.Repeated;
import q.Repeated;
import module q.m;
import java.util.*;

class Unused<Declared> extends NotOwn {
  Own own;
  int Field = used();
  Repeated repeated; // InComment

  Qualifier.Inner method(int Parameter) {
    @Annotation(Element = 1)
    int Variable = own.AfterDot;
    @InnerAnnotation Object other;
    Label:
    while (true) {
      break Label;
    }
    return own.<TypeArgument>call(own::AfterColons);
  }
}
