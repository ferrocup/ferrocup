import com.sun.source.doctree.DocCommentTree;
import com.sun.source.util.DocTrees;
import com.sun.tools.javac.api.JavacTrees;
import com.sun.tools.javac.parser.Tokens.Comment;

/** Where a comment is, on JDK 23 to 26. */
final class CommentRange {
    private CommentRange() {}

    static int start(Comment comment) {
        return comment.getPos().getStartPosition();
    }

    static int end(Comment comment) {
        return comment.getPos().getEndPosition(null);
    }

    /**
     * Makes javac give the content of a Markdown comment as it is written. Left alone, javac turns
     * the Markdown into other trees, and was seen to throw at a link with nothing but a line
     * terminator before its reference. The content starts at the same place either way.
     */
    static void leaveMarkdownAsWritten(DocTrees trees) {
        // With none, javac takes its own.
        ((JavacTrees) trees).setDocCommentTreeTransformer(
                new JavacTrees.DocCommentTreeTransformer() {
                    @Override
                    public String name() {
                        return "as-written";
                    }

                    @Override
                    public DocCommentTree transform(DocTrees trees, DocCommentTree comment) {
                        return comment;
                    }
                });
    }
}
