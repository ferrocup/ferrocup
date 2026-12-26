import com.sun.source.doctree.AttributeTree;
import com.sun.source.doctree.DocCommentTree;
import com.sun.source.doctree.DocTree;
import com.sun.source.doctree.LinkTree;
import com.sun.source.doctree.LiteralTree;
import com.sun.source.tree.CompilationUnitTree;
import com.sun.source.tree.Tree;
import com.sun.source.util.DocSourcePositions;
import com.sun.source.util.DocTreeScanner;
import com.sun.source.util.DocTrees;
import com.sun.source.util.JavacTask;
import com.sun.source.util.TreePath;
import com.sun.source.util.TreePathScanner;
import java.io.IOException;
import java.io.OutputStreamWriter;
import java.io.PrintWriter;
import java.nio.ByteBuffer;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import javax.tools.Diagnostic;
import javax.tools.DiagnosticListener;
import javax.tools.JavaCompiler;
import javax.tools.JavaFileObject;
import javax.tools.StandardJavaFileManager;
import javax.tools.ToolProvider;

/**
 * Prints the tree that the JDK that runs it reads from each documentation comment of Java files. The
 * design document docs/design/doc-comments.md says what it is for.
 *
 * <p>Usage: {@code DocAnswers <folder> <list>}, where the list is a file with one path inside the
 * folder on each line.
 *
 * <p>It prints one record on a line. A place is a byte offset into the file, or {@code -} where the
 * JDK gives none:
 *
 * <pre>
 * J (version) (vendor)            the JDK that ran: once, first
 * V (release)                     the version the files were read at: once
 * F (status) (path)               one for each file: ok, error, not-utf8, unreadable or crashed:(class)
 * D                               a documentation comment, followed by its tree
 * N (depth) (start) (end) (kind)  a node, before what it holds
 * L (signature)                   what a link in Markdown refers to, before its own record
 * </pre>
 *
 * <p>A file that the parser refuses has no other record. It is written in the Java of version 8, so
 * that each JDK compiles it, and uses javac's public interface alone.
 */
@SuppressWarnings({"deprecation", "removal"}) // JDK 27 has a newer way to ask for a node's position.
public final class DocAnswers {
    private DocAnswers() {}

    public static void main(String[] arguments) throws IOException {
        Path folder = Paths.get(arguments[0]);
        List<String> paths = Files.readAllLines(Paths.get(arguments[1]), StandardCharsets.UTF_8);
        PrintWriter out =
                new PrintWriter(new OutputStreamWriter(System.out, StandardCharsets.UTF_8));
        line(out, "J " + System.getProperty("java.runtime.version") + " "
                + System.getProperty("java.vendor"));
        // JDK 8 calls itself 1.8.
        line(out, "V " + System.getProperty("java.specification.version").replace("1.8", "8"));
        for (String path : paths) {
            String escaped = path.replace("\\", "\\\\").replace("\n", "\\n").replace("\r", "\\r");
            List<String> records = new ArrayList<String>();
            String status = read(folder.resolve(path), records);
            line(out, "F " + status + " " + escaped);
            for (String record : records) {
                line(out, record);
            }
        }
        if (out.checkError()) {
            throw new IOException("the answers could not be written");
        }
    }

    /** Ends a line with a line feed on every platform. */
    private static void line(PrintWriter out, String text) {
        out.write(text);
        out.write('\n');
    }

    /** Adds the records of one file, and gives its status. */
    private static String read(Path path, List<String> records) {
        String text;
        try {
            text =
                    StandardCharsets.UTF_8
                            .newDecoder()
                            .decode(ByteBuffer.wrap(Files.readAllBytes(path)))
                            .toString();
        } catch (CharacterCodingException exception) {
            return "not-utf8";
        } catch (IOException exception) {
            return "unreadable";
        }
        try {
            return parse(path, new Offsets(text), records) ? "ok" : "error";
        } catch (IOException | RuntimeException thrown) {
            // Only the innermost call is looked at, so what a call to the JDK throws is the JDK's.
            StackTraceElement[] calls = thrown.getStackTrace();
            if (calls.length > 0 && calls[0].getClassName().startsWith("DocAnswers")) {
                throw new IllegalStateException("a mistake in this program", thrown);
            }
            records.clear();
            return "crashed:" + thrown.getClass().getName();
        }
    }

    private static boolean parse(Path path, Offsets offsets, List<String> records)
            throws IOException {
        Errors errors = new Errors();
        JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
        StandardJavaFileManager files =
                compiler.getStandardFileManager(errors, null, StandardCharsets.UTF_8);
        // No option names a version: the JDK reads a comment as its own version has it.
        JavacTask task =
                (JavacTask)
                        compiler.getTask(
                                null,
                                files,
                                errors,
                                Collections.singletonList("-proc:none"),
                                null,
                                files.getJavaFileObjects(path.toFile()));
        List<CompilationUnitTree> units = new ArrayList<CompilationUnitTree>();
        for (CompilationUnitTree unit : task.parse()) {
            units.add(unit);
        }
        // To read a comment may report an error in it, which is none of the parse.
        if (errors.isAny) {
            return false;
        }
        for (CompilationUnitTree unit : units) {
            new Declarations(unit, DocTrees.instance(task), offsets, records)
                    .scan(new TreePath(unit), null);
        }
        return true;
    }

    /** Whether the parse reported an error, but for one about the name of the file. */
    private static final class Errors implements DiagnosticListener<JavaFileObject> {
        boolean isAny;

        @Override
        public void report(Diagnostic<? extends JavaFileObject> diagnostic) {
            isAny |=
                    diagnostic.getKind() == Diagnostic.Kind.ERROR
                            && !diagnostic.getCode().equals("compiler.err.bad.file.name");
        }
    }

    /** Adds the documentation comment of each declaration, as the trees come. */
    private static final class Declarations extends TreePathScanner<Void, Void> {
        private final CompilationUnitTree unit;
        private final DocTrees trees;
        private final Offsets offsets;
        private final List<String> records;
        /** Where the comments that were printed start. Two variables of one field share theirs. */
        private final Set<Long> printed = new HashSet<Long>();

        Declarations(
                CompilationUnitTree unit, DocTrees trees, Offsets offsets, List<String> records) {
            this.unit = unit;
            this.trees = trees;
            this.offsets = offsets;
            this.records = records;
        }

        @Override
        public Void scan(TreePath path, Void nothing) {
            print(path);
            return super.scan(path, nothing);
        }

        @Override
        public Void scan(Tree tree, Void nothing) {
            if (tree != null) {
                print(new TreePath(getCurrentPath(), tree));
            }
            return super.scan(tree, nothing);
        }

        private void print(TreePath path) {
            DocCommentTree comment = trees.getDocCommentTree(path);
            if (comment == null) {
                return;
            }
            DocSourcePositions positions = trees.getSourcePositions();
            long start = positions.getStartPosition(unit, comment, comment);
            if (start != Diagnostic.NOPOS && !printed.add(start)) {
                return;
            }
            records.add("D");
            new Nodes(unit, comment, positions, offsets, records).scan(comment, 0);
        }
    }

    /** Adds a record for each node of a comment, in the order of the JDK's own scanner. */
    private static final class Nodes extends DocTreeScanner<Void, Integer> {
        private final CompilationUnitTree unit;
        private final DocCommentTree comment;
        private final DocSourcePositions positions;
        private final Offsets offsets;
        private final List<String> records;

        Nodes(
                CompilationUnitTree unit,
                DocCommentTree comment,
                DocSourcePositions positions,
                Offsets offsets,
                List<String> records) {
            this.unit = unit;
            this.comment = comment;
            this.positions = positions;
            this.offsets = offsets;
            this.records = records;
        }

        @Override
        public Void scan(DocTree tree, Integer depth) {
            if (tree != null) {
                long start = positions.getStartPosition(unit, comment, tree);
                long end = positions.getEndPosition(unit, comment, tree);
                if (start == Diagnostic.NOPOS && tree instanceof LinkTree) {
                    String signature = ((LinkTree) tree).getReference().getSignature();
                    records.add("L " + signature.replaceAll("\\s+", " "));
                }
                records.add(
                        "N " + depth + " " + offsets.of(start) + " " + offsets.of(end)
                                + " " + tree.getKind().name());
                tree.accept(this, depth + 1);
            }
            return null;
        }

        // Before JDK 14 its scanner passes over what these two hold.

        @Override
        public Void visitLiteral(LiteralTree tree, Integer depth) {
            return scan(tree.getBody(), depth);
        }

        @Override
        public Void visitAttribute(AttributeTree tree, Integer depth) {
            return scan(tree.getValue(), depth);
        }
    }

    /** Turns the JDK's positions, which count UTF-16 code units, into offsets in the file's bytes. */
    private static final class Offsets {
        private final int[] bytes;

        Offsets(String text) {
            bytes = new int[text.length() + 1];
            int offset = 0;
            for (int index = 0; index < text.length(); index++) {
                bytes[index] = offset;
                char unit = text.charAt(index);
                // The two halves of a pair are four bytes, all of them after the first half.
                if (unit < 0x80) {
                    offset += 1;
                } else if (unit < 0x800) {
                    offset += 2;
                } else if (Character.isHighSurrogate(unit)) {
                    offset += 4;
                } else if (!Character.isLowSurrogate(unit)) {
                    offset += 3;
                }
            }
            bytes[text.length()] = offset;
        }

        String of(long position) {
            if (position == Diagnostic.NOPOS) {
                return "-";
            }
            if (position < 0 || position >= bytes.length) {
                throw new IllegalStateException("the place " + position + " is outside the file");
            }
            return Integer.toString(bytes[(int) position]);
        }
    }
}
