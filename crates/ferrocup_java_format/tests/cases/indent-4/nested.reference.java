import q.B;
import q.A;

class Nested {
    A a;
    B b;

    void run() {
        if (a.first()) {
            b.second(a);
        }
    }
}
