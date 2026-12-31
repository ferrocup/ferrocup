import com.sun.source.util.DocTrees;
import com.sun.tools.javac.parser.Tokens.Comment;

/** Where a comment is, on a JDK before 23. Its scanner does not say, so each answer is -1. */
final class CommentRange {
    private CommentRange() {}

    static int start(Comment comment) {
        return -1;
    }

    static int end(Comment comment) {
        return -1;
    }

    /** A JDK before 23 has no Markdown comment. */
    static void leaveMarkdownAsWritten(DocTrees trees) {}
}
