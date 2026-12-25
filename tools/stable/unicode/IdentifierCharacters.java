/**
 * Prints which characters may be in a Java identifier, as the class {@code Character} of the JDK that
 * runs it says.
 *
 * <p>After a line for the JDK and one for its Java version, each line is a run of code points with
 * the same three answers: the first and the last in hexadecimal, and whether each may start an
 * identifier, may be part of one, and is ignorable in one, as three digits.
 *
 * <p>It is written in the Java of version 8, so that each JDK compiles it.
 */
public final class IdentifierCharacters {
    private IdentifierCharacters() {}

    public static void main(String[] arguments) {
        StringBuilder out = new StringBuilder();
        out.append("J ").append(System.getProperty("java.runtime.version"));
        out.append(' ').append(System.getProperty("java.vendor")).append('\n');
        // JDK 8 calls itself 1.8.
        String version = System.getProperty("java.specification.version").replace("1.8", "8");
        out.append("V ").append(version).append('\n');
        int first = 0;
        for (int next = 1; next <= Character.MAX_CODE_POINT + 1; next++) {
            if (next > Character.MAX_CODE_POINT || !answers(next).equals(answers(first))) {
                out.append(Integer.toHexString(first)).append(' ');
                out.append(Integer.toHexString(next - 1)).append(' ');
                out.append(answers(first)).append('\n');
                first = next;
            }
        }
        System.out.print(out);
        if (System.out.checkError()) {
            System.err.println("the characters could not be written");
            System.exit(1);
        }
    }

    private static String answers(int character) {
        return digit(Character.isJavaIdentifierStart(character))
                + digit(Character.isJavaIdentifierPart(character))
                + digit(Character.isIdentifierIgnorable(character));
    }

    private static String digit(boolean answer) {
        return answer ? "1" : "0";
    }
}
