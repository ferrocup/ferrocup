package a.b;

import static q.S.Element;
import static q.S.used;

import module q.m;

import a.b.c.NotOwn;
import java.util.*;
import q.Annotation;
import q.InnerAnnotation;
import q.Qualifier;
import q.Repeated;
import q.TypeArgument;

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
