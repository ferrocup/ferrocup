package a;

import a.H.In;
import a.b.S;
import java.lang.annotation.*;
import java.util.Vector;

@Retention(RetentionPolicy.RUNTIME)
@interface User {
  Class<?>[] value() default {In.class, S.class};
}
