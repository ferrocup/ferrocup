import java.io.IOException;
import java.io.OutputStreamWriter;
import java.io.PrintWriter;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import jdk.internal.org.commonmark.ext.gfm.tables.TablesExtension;
import jdk.internal.org.commonmark.node.Node;
import jdk.internal.org.commonmark.node.SourceSpan;
import jdk.internal.org.commonmark.parser.IncludeSourceSpans;
import jdk.internal.org.commonmark.parser.Parser;

/**
 * Adds to what DocAnswers printed how the Markdown parser of the JDK that runs it reads each
 * description of a Markdown comment. The design document docs/design/doc-comments.md says what it is
 * for.
 *
 * <p>Usage: {@code MarkdownAnswers <folder> <answers> <links>}. The answers are those of DocAnswers
 * for the files of the folder, on a JDK with only the module jdk.compiler. The links are what it
 * printed on one with all of its modules, of which the {@code L} records are taken.
 *
 * <p>After the {@code N} records of a comment it prints:
 *
 * <pre>
 * M (depth) (start) (end) (class)  a node, before what it holds; a place is as in DocAnswers
 * </pre>
 *
 * <p>The text that is parsed is that of the file at the nodes of the description, without what is
 * before the content of a line, and with U+FFFC in the place of each tag.
 */
public final class MarkdownAnswers {
    private MarkdownAnswers() {}

    private static final Parser PARSER =
            Parser.builder()
                    .extensions(List.of(TablesExtension.create()))
                    .includeSourceSpans(IncludeSourceSpans.BLOCKS_AND_INLINES)
                    .build();

    public static void main(String[] arguments) throws IOException {
        Path folder = Paths.get(arguments[0]);
        List<String> answers = Files.readAllLines(Paths.get(arguments[1]), StandardCharsets.UTF_8);
        List<String> links = Files.readAllLines(Paths.get(arguments[2]), StandardCharsets.UTF_8);
        List<String> printed = new ArrayList<>();
        Source source = null;
        int link = 0;
        for (int index = 0; index < answers.size(); ) {
            String line = answers.get(index);
            index += 1;
            if (line.startsWith("F ")) {
                while (!links.get(link).startsWith("F ")) {
                    link += 1;
                }
                // A file that one of the two runs could not read is no answer.
                boolean isRead = line.startsWith("F ok ");
                printed.add(isRead ? links.get(link) : line);
                link += 1;
                if (isRead && !links.get(link - 1).equals(line)) {
                    while (index < answers.size() && !answers.get(index).startsWith("F ")) {
                        index += 1;
                    }
                }
                source = isRead ? new Source(folder.resolve(path(line))) : null;
                continue;
            }
            printed.add(line);
            if (!line.equals("D")) {
                continue;
            }
            List<Element> elements = new ArrayList<>();
            while (index < answers.size() && answers.get(index).startsWith("N ")) {
                printed.add(answers.get(index));
                elements.add(new Element(answers.get(index)));
                index += 1;
            }
            if (!links.get(link).equals("D")) {
                throw new IllegalStateException("the two runs have not the same comments");
            }
            link += 1;
            source.describe(elements, printed);
            while (link < links.size() && links.get(link).matches("[NL] .*")) {
                if (links.get(link).startsWith("L ")) {
                    printed.add(links.get(link));
                }
                link += 1;
            }
        }
        PrintWriter out =
                new PrintWriter(new OutputStreamWriter(System.out, StandardCharsets.UTF_8));
        for (String line : printed) {
            out.write(line);
            out.write('\n');
        }
        if (out.checkError()) {
            throw new IOException("the answers could not be written");
        }
    }

    private static String path(String record) {
        String path = record.substring("F ok ".length());
        if (path.contains("\\")) {
            throw new IllegalStateException("a path with a backslash");
        }
        return path;
    }

    /** A node that DocAnswers printed. */
    private static final class Element {
        final int depth;
        final int start;
        final int end;
        final String kind;

        Element(String record) {
            String[] fields = record.split(" ");
            depth = Integer.parseInt(fields[1]);
            start = fields[2].equals("-") ? -1 : Integer.parseInt(fields[2]);
            end = fields[3].equals("-") ? -1 : Integer.parseInt(fields[3]);
            kind = fields[4];
        }
    }

    /** A file, by its bytes. */
    private static final class Source {
        private final byte[] bytes;
        /** A line with something before the comment that starts in it, and where its content is. */
        private int sharedLine = -1;

        private int sharedLineContent = -1;

        Source(Path path) throws IOException {
            bytes = Files.readAllBytes(path);
        }

        /** Adds the records of each description in a comment. */
        void describe(List<Element> elements, List<String> records) {
            if (elements.isEmpty() || !isMarkdown(elements.get(0).start)) {
                return;
            }
            int shared = sharedIndentation(elements.get(0).start);
            // For each depth, the nodes so far that may be one description.
            List<List<Element>> open = new ArrayList<>();
            for (Element element : elements) {
                while (open.size() > element.depth + 1) {
                    parse(open.remove(open.size() - 1), shared, records);
                }
                while (open.size() <= element.depth) {
                    open.add(new ArrayList<>());
                }
                if (isInline(element)) {
                    open.get(element.depth).add(element);
                } else {
                    parse(open.set(element.depth, new ArrayList<>()), shared, records);
                }
            }
            while (!open.isEmpty()) {
                parse(open.remove(open.size() - 1), shared, records);
            }
        }

        private boolean isInline(Element element) {
            if (element.kind.equals("DOC_COMMENT") || element.kind.equals("TEXT")) {
                return false;
            }
            return element.kind.equals("MARKDOWN")
                    || element.kind.equals("ESCAPE")
                    || (element.start >= 0
                            && element.start < element.end
                            && character(element.start, element.end).equals("{"));
        }

        /** Where a Unicode escape that starts at a place ends, or the place itself if none does. */
        private int escapeEnd(int index) {
            int before = index;
            while (at(before - 1) == '\\') {
                before -= 1;
            }
            // After an odd number of others, a backslash starts no escape (JLS 3.3).
            if (at(index) != '\\' || (index - before) % 2 == 1 || at(index + 1) != 'u') {
                return index;
            }
            int digits = index + 1;
            while (at(digits) == 'u') {
                digits += 1;
            }
            for (int digit = digits; digit < digits + 4; digit++) {
                if (Character.digit(at(digit), 16) < 0) {
                    return index;
                }
            }
            return digits + 4;
        }

        /** Where the character that starts at a place ends. */
        private int characterEnd(int index) {
            int end = escapeEnd(index);
            if (end > index) {
                return end;
            }
            end = index + 1;
            while ((at(end) & 0xC0) == 0x80) {
                end += 1;
            }
            return end;
        }

        /** The character that starts at a place, as Java reads it. */
        private String character(int index, int most) {
            int end = Math.min(characterEnd(index), most);
            String written = new String(bytes, index, end - index, StandardCharsets.UTF_8);
            if (escapeEnd(index) != end) {
                return written;
            }
            String digits = written.substring(written.length() - 4);
            return String.valueOf((char) Integer.parseInt(digits, 16));
        }

        private char at(int index) {
            return index >= 0 && index < bytes.length ? (char) (bytes[index] & 0xFF) : '\n';
        }

        private int lineStart(int index) {
            int start = index;
            while (!isLineEnd(at(start - 1))) {
                start -= 1;
            }
            return start;
        }

        private static boolean isLineEnd(char value) {
            return value == '\n' || value == '\r';
        }

        private static boolean isBlank(char value) {
            return value == ' ' || value == '\t' || value == '\f';
        }

        private int skipBlanks(int index, int most) {
            int end = index;
            while (end - index < most && isBlank(at(end))) {
                end += 1;
            }
            return end;
        }

        /** Where the content after the {@code ///} of a line starts, or -1 if it has none. */
        private int content(int line) {
            if (line == sharedLine) {
                return sharedLineContent;
            }
            int mark = skipBlanks(line, Integer.MAX_VALUE);
            boolean isComment = at(mark) == '/' && at(mark + 1) == '/' && at(mark + 2) == '/';
            return isComment ? mark + 3 : -1;
        }

        private boolean isMarkdown(int start) {
            if (start < 0 || content(lineStart(start)) >= 0) {
                return start >= 0;
            }
            int mark = start;
            while (isBlank(at(mark - 1))) {
                mark -= 1;
            }
            if (at(mark - 1) != '/' || at(mark - 2) != '/' || at(mark - 3) != '/') {
                return false;
            }
            sharedLine = lineStart(start);
            sharedLineContent = mark;
            return true;
        }

        /** The first place from a place on that is content. The JDK may start a node before that. */
        private int firstContent(int index, int shared) {
            int line = content(lineStart(index));
            if (line >= 0 && index < skipBlanks(line, shared)) {
                return skipBlanks(line, shared);
            }
            // A node may start inside a Unicode escape too.
            for (int before = index - 1; before >= 0 && index - before < 12; before--) {
                if (escapeEnd(before) > index) {
                    return escapeEnd(before);
                }
            }
            return index;
        }

        private int nextLine(int line) {
            int end = line;
            while (end < bytes.length && !isLineEnd(at(end))) {
                end += 1;
            }
            return at(end) == '\r' && at(end + 1) == '\n' ? end + 2 : end + 1;
        }

        /** The white space that each line of the comment around a place starts with. */
        private int sharedIndentation(int start) {
            int line = lineStart(start);
            while (line > 0) {
                int before = line - 1;
                if (at(before) == '\n' && at(before - 1) == '\r') {
                    before -= 1;
                }
                if (content(lineStart(before)) < 0) {
                    break;
                }
                line = lineStart(before);
            }
            int shared = Integer.MAX_VALUE;
            for (; line < bytes.length && content(line) >= 0; line = nextLine(line)) {
                int text = skipBlanks(content(line), Integer.MAX_VALUE);
                if (!isLineEnd(at(text))) {
                    shared = Math.min(shared, text - content(line));
                }
            }
            return shared;
        }

        private void parse(List<Element> description, int shared, List<String> records) {
            if (description.isEmpty()) {
                return;
            }
            Content content = new Content();
            int index = firstContent(description.get(0).start, shared);
            for (Element element : description) {
                index = copy(index, element.start, shared, content);
                if (element.kind.equals("MARKDOWN")) {
                    index = copy(index, element.end, shared, content);
                } else {
                    content.add("\uFFFC", element.start, element.end);
                    index = element.end;
                }
            }
            content.parse(records);
        }

        /** Adds the text between two places, and gives where it stopped. */
        private int copy(int from, int to, int shared, Content content) {
            int index = from;
            while (index < to) {
                int end;
                if (isLineEnd(at(index))) {
                    end = nextLine(index);
                    int line = content(end);
                    content.add("\n", index, end);
                    end = line < 0 ? end : skipBlanks(line, shared);
                } else {
                    end = characterEnd(index);
                    content.add(character(index, end), index, end);
                }
                index = end;
            }
            return index;
        }
    }

    /** The text of a description, and where each part of it is in the file. */
    private static final class Content {
        private final StringBuilder text = new StringBuilder();
        private final List<Integer> starts = new ArrayList<>();
        private final List<Integer> ends = new ArrayList<>();
        private final List<Integer> lines = new ArrayList<>(List.of(0));

        void add(String part, int start, int end) {
            for (int unit = 0; unit < part.length(); unit++) {
                starts.add(start);
                ends.add(end);
            }
            text.append(part);
            if (part.equals("\n")) {
                lines.add(text.length());
            }
        }

        void parse(List<String> records) {
            Node document = PARSER.parse(text.toString());
            show(document.getFirstChild(), 0, records);
        }

        private void show(Node first, int depth, List<String> records) {
            for (Node node = first; node != null; node = node.getNext()) {
                // The parser gives a definition no last span when the next line only starts like a title.
                List<SourceSpan> spans = new ArrayList<>(node.getSourceSpans());
                spans.removeIf(Objects::isNull);
                String range = "- -";
                if (!spans.isEmpty()) {
                    SourceSpan last = spans.get(spans.size() - 1);
                    int end = index(last) + last.getLength();
                    if (index(spans.get(0)) < end) {
                        range = starts.get(index(spans.get(0))) + " " + ends.get(end - 1);
                    }
                }
                records.add("M " + depth + " " + range + " " + node.getClass().getSimpleName());
                show(node.getFirstChild(), depth + 1, records);
            }
        }

        private int index(SourceSpan span) {
            return lines.get(span.getLineIndex()) + span.getColumnIndex();
        }
    }
}
