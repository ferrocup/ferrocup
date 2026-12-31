import com.sun.source.doctree.DocCommentTree;
import com.sun.source.tree.BinaryTree;
import com.sun.source.tree.CompilationUnitTree;
import com.sun.source.tree.Tree;
import com.sun.source.util.DocSourcePositions;
import com.sun.source.util.DocTrees;
import com.sun.source.util.JavacTask;
import com.sun.source.util.SourcePositions;
import com.sun.source.util.TreePath;
import com.sun.source.util.TreePathScanner;
import com.sun.source.util.TreeScanner;
import com.sun.source.util.Trees;
import com.sun.tools.javac.api.BasicJavacTask;
import com.sun.tools.javac.parser.Scanner;
import com.sun.tools.javac.parser.ScannerFactory;
import com.sun.tools.javac.parser.Tokens.Comment;
import com.sun.tools.javac.parser.Tokens.Token;
import com.sun.tools.javac.parser.Tokens.TokenKind;
import com.sun.tools.javac.util.Log;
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
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import javax.tools.Diagnostic;
import javax.tools.DiagnosticListener;
import javax.tools.JavaCompiler;
import javax.tools.JavaFileObject;
import javax.tools.StandardJavaFileManager;
import javax.tools.ToolProvider;

/**
 * Prints what the javac of the JDK that runs it reads from Java files: whether it accepts each, its
 * tokens, its comments, its trees and the documentation comment of each declaration. The design
 * document docs/design/javac-comparison.md describes what is printed.
 *
 * <p>Usage: {@code JavacAnswers <folder> <list>}, where the list is a file with one path inside the
 * folder on each line.
 *
 * <p>It is written in the Java of version 8, so that each JDK compiles it. Beyond javac's public
 * interface it uses these classes, whose names and signatures {@code javap} gave: {@code
 * BasicJavacTask}, {@code Scanner}, {@code ScannerFactory}, {@code Tokens.Token}, {@code
 * Tokens.TokenKind}, {@code Tokens.Comment}, {@code Log} and {@code Context}, and {@code
 * JCDiagnostic.DiagnosticPosition} and {@code JavacTrees} in {@code CommentRange}. That class has a
 * source file for each way that a JDK gives a comment's range.
 */
@SuppressWarnings({"deprecation", "removal"}) // JDK 27 has a newer way to ask for a tree's position.
public final class JavacAnswers {
    /** The stack of the thread that runs javac. It parsed ten times Ferrocup's limit on nesting. */
    private static final long STACK_SIZE = 1L << 30;

    /** The longest chain of operators whose starts are also asked for one by one. */
    private static final int CHECKED_CHAIN = 100;

    private JavacAnswers() {}

    public static void main(String[] arguments) throws Exception {
        final Path folder = Paths.get(arguments[0]);
        final List<String> paths =
                Files.readAllLines(Paths.get(arguments[1]), StandardCharsets.UTF_8);
        final PrintWriter out =
                new PrintWriter(new OutputStreamWriter(System.out, StandardCharsets.UTF_8));
        final Throwable[] failure = new Throwable[1];
        Thread thread =
                new Thread(
                        null,
                        new Runnable() {
                            @Override
                            public void run() {
                                try {
                                    print(folder, paths, out);
                                } catch (Throwable thrown) {
                                    failure[0] = thrown;
                                }
                            }
                        },
                        "javac",
                        STACK_SIZE);
        thread.start();
        thread.join();
        out.flush();
        if (failure[0] != null) {
            failure[0].printStackTrace();
            System.exit(1);
        }
        if (out.checkError()) {
            System.err.println("the answers could not be written");
            System.exit(1);
        }
    }

    private static void print(Path folder, List<String> paths, PrintWriter out) {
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
        Offsets offsets = new Offsets(text);
        try {
            boolean isAccepted = parse(path, offsets, records);
            return isAccepted ? "ok" : "error";
        } catch (WrongAnswer | LinkageError unusable) {
            throw unusable;
        } catch (Throwable thrown) {
            // Only the innermost call is looked at, so what a wrong call to the JDK throws inside
            // the JDK still counts as javac's.
            StackTraceElement[] calls = thrown.getStackTrace();
            boolean isOurs =
                    calls.length > 0 && calls[0].getClassName().startsWith("JavacAnswers");
            if (isOurs && !(thrown instanceof StackOverflowError)) {
                throw new WrongAnswer("a mistake in this program", thrown);
            }
            // A file that makes javac throw has no answer, and the next file is read all the same.
            records.clear();
            return "crashed:" + thrown.getClass().getName();
        }
    }

    private static boolean parse(Path path, Offsets offsets, List<String> records)
            throws IOException {
        Errors errors = new Errors();
        Task parsed = new Task(path, errors);
        List<CompilationUnitTree> units = new ArrayList<CompilationUnitTree>();
        for (CompilationUnitTree unit : parsed.task.parse()) {
            units.add(unit);
        }
        addErrors("E", errors, offsets, records);
        // To read a documentation comment may report an error in it, which is none of the parse.
        boolean isAccepted = errors.found.isEmpty();
        scan(path, offsets, records);
        // javac makes up trees for what it cannot read, and nothing compares them. They are not even
        // looked at: javac 8 was seen to throw when it was asked where one starts. The name of the
        // file has nothing to do with what is in it.
        boolean isReadWhole = true;
        for (Diagnostic<? extends JavaFileObject> error : errors.found) {
            isReadWhole &= error.getCode().equals("compiler.err.bad.file.name");
        }
        if (isReadWhole) {
            SourcePositions positions = Trees.instance(parsed.task).getSourcePositions();
            for (CompilationUnitTree unit : units) {
                new TreePrinter(unit, positions, offsets, records).scan(unit, 0);
            }
            DocTrees trees = DocTrees.instance(parsed.task);
            CommentRange.leaveMarkdownAsWritten(trees);
            for (CompilationUnitTree unit : units) {
                new CommentPrinter(unit, trees, offsets, records).scan(new TreePath(unit), null);
            }
        }
        return isAccepted;
    }

    /** Adds a record for each error. */
    private static void addErrors(
            String record, Errors errors, Offsets offsets, List<String> records) {
        for (Diagnostic<? extends JavaFileObject> error : errors.found) {
            records.add(
                    record + " " + offsets.of(error.getStartPosition())
                            + " " + offsets.of(error.getEndPosition())
                            + " " + offsets.of(error.getPosition())
                            + " " + error.getCode());
        }
    }

    /**
     * Adds the errors, the tokens and the comments of a file, as javac's scanner alone gives them.
     * The parse has reported the errors too, but only here is it known that they are the scanner's:
     * not each of them makes a token of the kind {@code ERROR}.
     */
    private static void scan(Path path, Offsets offsets, List<String> records) throws IOException {
        Errors errors = new Errors();
        List<String> tokens = new ArrayList<String>();
        addTokens(new Task(path, errors), offsets, tokens);
        addErrors("S", errors, offsets, records);
        records.addAll(tokens);
    }

    private static void addTokens(Task scanned, Offsets offsets, List<String> records)
            throws IOException {
        com.sun.tools.javac.util.Context context =
                ((BasicJavacTask) scanned.task).getContext();
        Log.instance(context).useSource(scanned.file);
        Scanner scanner =
                ScannerFactory.instance(context)
                        .newScanner(scanned.file.getCharContent(true), true);
        while (true) {
            scanner.nextToken();
            Token token = scanner.token();
            if (token.comments != null) {
                List<Comment> comments = new ArrayList<Comment>(token.comments);
                // javac has the last one first.
                Collections.reverse(comments);
                for (Comment comment : comments) {
                    records.add(
                            "C " + offsets.of(CommentRange.start(comment))
                                    + " " + offsets.of(CommentRange.end(comment))
                                    + " " + comment.getStyle().name());
                }
            }
            if (token.kind == TokenKind.EOF) {
                return;
            }
            records.add(
                    "T " + offsets.of(token.pos) + " " + offsets.of(token.endPos)
                            + " " + token.kind.name());
        }
    }

    /**
     * A task of javac's for one file.
     *
     * <p>The file is one of javac's own file objects. Given its text from memory, the javac of JDK 8
     * to 15 leaves out one whitespace character at the end, and does not refuse every file that it
     * refuses from a disk.
     */
    private static final class Task {
        final JavacTask task;
        final JavaFileObject file;

        Task(Path path, Errors errors) {
            JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
            StandardJavaFileManager files =
                    compiler.getStandardFileManager(errors, null, StandardCharsets.UTF_8);
            file = files.getJavaFileObjects(path.toFile()).iterator().next();
            // No option names a version: the JDK reads Java as its own version has it.
            task =
                    (JavacTask)
                            compiler.getTask(
                                    null,
                                    files,
                                    errors,
                                    Collections.singletonList("-proc:none"),
                                    null,
                                    Collections.singletonList(file));
        }
    }

    /** The errors javac reports, in its order. */
    private static final class Errors implements DiagnosticListener<JavaFileObject> {
        final List<Diagnostic<? extends JavaFileObject>> found =
                new ArrayList<Diagnostic<? extends JavaFileObject>>();

        @Override
        public void report(Diagnostic<? extends JavaFileObject> diagnostic) {
            if (diagnostic.getKind() == Diagnostic.Kind.ERROR) {
                found.add(diagnostic);
            }
        }
    }

    /** Adds a record for each tree, in the order of javac's own scanner of trees. */
    private static final class TreePrinter extends TreeScanner<Void, Integer> {
        private final CompilationUnitTree unit;
        private final SourcePositions positions;
        private final Offsets offsets;
        private final List<String> records;
        /** The start of each operator in a chain that was entered. */
        private final Map<Tree, Long> chains = new IdentityHashMap<Tree, Long>();

        TreePrinter(
                CompilationUnitTree unit,
                SourcePositions positions,
                Offsets offsets,
                List<String> records) {
            this.unit = unit;
            this.positions = positions;
            this.offsets = offsets;
            this.records = records;
        }

        @Override
        public Void scan(Tree tree, Integer depth) {
            if (tree != null) {
                records.add(
                        "N " + depth + " " + offsets.of(start(tree))
                                + " " + offsets.of(positions.getEndPosition(unit, tree))
                                + " " + tree.getKind().name());
                tree.accept(this, depth + 1);
            }
            return null;
        }

        /**
         * The start of a tree. An operator starts where its left operand does. javac finds that by
         * going down the chain, once for each operator that is asked about, so a chain is asked
         * about once, at its bottom.
         */
        private long start(Tree tree) {
            if (!(tree instanceof BinaryTree)) {
                return positions.getStartPosition(unit, tree);
            }
            Long known = chains.get(tree);
            if (known != null) {
                return known;
            }
            List<Tree> chain = new ArrayList<Tree>();
            Tree bottom = tree;
            while (bottom instanceof BinaryTree) {
                chain.add(bottom);
                bottom = ((BinaryTree) bottom).getLeftOperand();
            }
            long start = positions.getStartPosition(unit, bottom);
            for (Tree operator : chain) {
                if (chain.size() <= CHECKED_CHAIN
                        && positions.getStartPosition(unit, operator) != start) {
                    throw new WrongAnswer("an operator does not start where its left operand does");
                }
                chains.put(operator, start);
            }
            return start;
        }
    }

    /** Adds a record for each declaration that has a documentation comment, as the trees come. */
    private static final class CommentPrinter extends TreePathScanner<Void, Void> {
        private final CompilationUnitTree unit;
        private final DocTrees trees;
        private final Offsets offsets;
        private final List<String> records;

        CommentPrinter(
                CompilationUnitTree unit, DocTrees trees, Offsets offsets, List<String> records) {
            this.unit = unit;
            this.trees = trees;
            this.offsets = offsets;
            this.records = records;
        }

        @Override
        public Void scan(TreePath path, Void nothing) {
            // The tree of the file stands for its package on JDK 8, which has no tree for one. A
            // comment that it has in a file without a package documents no declaration.
            if (unit.getPackageName() != null) {
                print(path);
            }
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
            if (comment != null) {
                DocSourcePositions positions = trees.getSourcePositions();
                long start = positions.getStartPosition(unit, path.getLeaf());
                long content = positions.getStartPosition(unit, comment, comment);
                records.add("D " + offsets.of(start) + " " + offsets.of(content));
            }
        }
    }

    /** What this program takes for granted about javac is wrong. No file is left out for it. */
    private static final class WrongAnswer extends RuntimeException {
        private static final long serialVersionUID = 1;

        WrongAnswer(String message) {
            super(message);
        }

        WrongAnswer(String message, Throwable cause) {
            super(message, cause);
        }
    }

    /** Turns javac's positions, which count UTF-16 code units, into offsets in the file's bytes. */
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
                throw new WrongAnswer("javac gave the position " + position + ", outside the file");
            }
            return Integer.toString(bytes[(int) position]);
        }
    }
}
