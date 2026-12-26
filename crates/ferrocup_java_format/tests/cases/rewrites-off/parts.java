

/* The license. */
@Marker  @Marker
/* before */ package p . q ;
// The first import.
import   q.A; // trails
import q.B  ; /* leads the class */ class Parts {}
interface Second {} // trails too
/* leads */ class Third {} class Fourth {}


// between

class Fifth {}

// after


/* the end */
