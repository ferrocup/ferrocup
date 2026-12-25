import com.sun.tools.javac.parser.Tokens.Comment;

/** Where a comment is, from JDK 27. */
final class CommentRange {
    private CommentRange() {}

    static int start(Comment comment) {
        return comment.getPos().getStartPosition();
    }

    static int end(Comment comment) {
        return comment.getPos().getEndPosition();
    }
}
