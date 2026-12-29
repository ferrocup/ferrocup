//! Ferrocup's expressions in the terms of javac's.

use ferrocup_java_syntax::ast::{
    ArrayCreationExpr, BinaryExpr, CastType, ChainExpr, ChainStart, ChainStep, ConstructorCallExpr,
    Expr, InferredParameter, LambdaBody, LambdaExpr, LambdaParameter, LambdaParameterList,
    LiteralExpr, NewExpr, PrefixExpr, TypeArguments, TypeTest, TypedNode as _,
};
use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{Offset, SourceText, TextRange};

use crate::answers::Tree;
use crate::tokens::translated;
use crate::trees::Writer;

impl Writer<'_> {
    pub(crate) fn expression(&mut self, expression: Expr<'_>) {
        let first = self.records.len();
        self.expression_as_written(expression);
        let is_annotated = expression.syntax().first_token().kind() == SyntaxKind::At;
        if is_annotated && self.version < JavaVersion::JAVA_26 {
            // What starts with a method reference starts where that does, which is after its annotations.
            let written = self.records[first].start;
            let mut trees = self.records[first..].iter();
            let reference = trees.position(|tree| tree.kind == "MEMBER_REFERENCE");
            let reference = first + reference.expect("nothing else starts with an annotation");
            let start = self.records[reference].start;
            for tree in &mut self.records[first..reference] {
                if tree.start == written {
                    tree.start = start;
                }
            }
        }
    }

    fn expression_as_written(&mut self, expression: Expr<'_>) {
        let range = expression.syntax().range();
        match expression {
            Expr::NameExpr(name) => self.identifier(name.name().expect("it has a name")),
            Expr::LiteralExpr(literal) => self.literal(literal),
            Expr::ThisExpr(_) => self.tree("IDENTIFIER", range, |_| {}),
            Expr::ParenExpr(paren) => self.tree("PARENTHESIZED", range, |writer| {
                writer.expression(paren.expr().expect("something is in it"));
            }),
            Expr::ClassLiteralExpr(literal) => self.tree("MEMBER_SELECT", range, |writer| {
                writer.type_(literal.named().expect("a class literal has a type"));
            }),
            Expr::CallExpr(call) => self.tree("METHOD_INVOCATION", range, |writer| {
                writer.identifier(call.name().expect("a call has a name"));
                writer.arguments(call.arguments());
            }),
            Expr::ConstructorCallExpr(call) => self.constructor_call(call),
            Expr::NewExpr(new) => self.new_object(range, None, new),
            Expr::ArrayCreationExpr(new) => self.new_array(new),
            Expr::ChainExpr(chain) => {
                let steps: Vec<_> = chain.steps().collect();
                self.chain(chain, &steps);
            }
            Expr::PrefixExpr(prefix) => self.prefix(prefix),
            Expr::CastExpr(cast) => self.tree("TYPE_CAST", range, |writer| {
                match cast.target().expect("a cast has a type") {
                    CastType::Type(type_) => writer.type_(type_),
                    CastType::IntersectionType(types) => {
                        // It starts at the parenthesis.
                        let end = types.syntax().range().end();
                        let range = TextRange::new(range.start(), end).expect("it is inside");
                        writer.tree("INTERSECTION_TYPE", range, |writer| {
                            for type_ in types.types() {
                                writer.type_(type_);
                            }
                        });
                    }
                }
                writer.expression(cast.operand().expect("a cast has an operand"));
            }),
            Expr::BinaryExpr(run) => self.run(run),
            Expr::InstanceofExpr(test) => self.tree("INSTANCE_OF", range, |writer| {
                writer.expression(test.value().expect("it has a value"));
                match test.tested().expect("it has a type") {
                    TypeTest::Type(type_) => writer.type_(type_),
                    TypeTest::Pattern(pattern) => writer.pattern(pattern),
                }
            }),
            Expr::LambdaExpr(lambda) => self.lambda(lambda),
            Expr::SwitchExpr(switch) => self.tree("SWITCH_EXPRESSION", range, |writer| {
                writer.condition(switch.selector());
                writer.switch_block(switch.switch_block(), true);
            }),
            Expr::ConditionalExpr(choice) => {
                self.tree("CONDITIONAL_EXPRESSION", range, |writer| {
                    writer.expression(choice.condition().expect("it has a condition"));
                    writer.expression(choice.when_true().expect("it has a value"));
                    writer.expression(choice.when_false().expect("it has another"));
                });
            }
            Expr::AssignExpr(assignment) => {
                let operator = operator(self.text, assignment.operators());
                self.tree(assignment_kind(&operator), range, |writer| {
                    writer.expression(assignment.target().expect("it has a target"));
                    writer.expression(assignment.value().expect("it has a value"));
                });
            }
        }
    }

    fn literal(&mut self, literal: LiteralExpr<'_>) {
        self.tree(literal_kind(literal), literal.syntax().range(), |_| {});
    }

    /// javac has a `-` and a decimal number after it as one literal, but for a zero, and has the steps
    /// after the number, as in `-1L.a`, apply to that literal.
    fn prefix(&mut self, prefix: PrefixExpr<'_>) {
        let range = prefix.syntax().range();
        let operator = prefix.operator().expect("it has an operator");
        let operand = prefix.operand().expect("it has an operand");
        if operator.kind() == SyntaxKind::Minus
            && let Expr::LiteralExpr(literal) = operand
            && is_negated(literal)
        {
            self.tree(literal_kind(literal), range, |_| {});
            return;
        }
        if start_of_negated(operand.syntax()) < operand.syntax().range().start() {
            self.expression(operand);
            return;
        }
        let kind = match operator.kind() {
            SyntaxKind::PlusPlus => "PREFIX_INCREMENT",
            SyntaxKind::MinusMinus => "PREFIX_DECREMENT",
            SyntaxKind::Plus => "UNARY_PLUS",
            SyntaxKind::Minus => "UNARY_MINUS",
            SyntaxKind::Bang => "LOGICAL_COMPLEMENT",
            SyntaxKind::Tilde => "BITWISE_COMPLEMENT",
            kind => panic!("{kind:?} is no operator before its operand"),
        };
        self.tree(kind, range, |writer| writer.expression(operand));
    }

    /// `a + b - c` as `a + b` inside it, and `a` inside that. javac has strings that are next to each
    /// other in the outermost run of `+` as one.
    fn run(&mut self, run: BinaryExpr<'_>) {
        let mut operands: Vec<Vec<Expr<'_>>> = Vec::new();
        let mut operators: Vec<String> = Vec::new();
        let mut written = String::new();
        for child in run.syntax().children_with_tokens() {
            match child {
                SyntaxElement::Token(token) if token.kind().is_skipped() => {}
                SyntaxElement::Token(token) => {
                    written.push_str(&translated(self.text, token.range()));
                }
                SyntaxElement::Node(node) => {
                    if !written.is_empty() {
                        operators.push(std::mem::take(&mut written));
                    }
                    operands.extend(Expr::cast(node).map(|operand| vec![operand]));
                }
            }
        }
        let count = operands.len();
        let is_outermost = !run.syntax().parent().is_some_and(|parent| {
            BinaryExpr::cast(parent).is_some() || is_inside_test(run, parent)
        });
        if is_outermost && operators.last().is_some_and(|last| last == "+") {
            // From the end up to the last operator that is no `+`.
            let mut index = operators.len();
            while let Some(before) = index.checked_sub(1)
                && operators[before] == "+"
            {
                let is_string =
                    |operands: &Vec<Expr<'_>>| operands.iter().all(|&one| is_string(one));
                // One that another operator has already taken is not next to the string after it.
                let is_free = before
                    .checked_sub(1)
                    .is_none_or(|index| operators[index] == "+");
                if is_free && is_string(&operands[before]) && is_string(&operands[index]) {
                    let joined = operands.remove(index);
                    operands[before].extend(joined);
                    operators.remove(before);
                }
                index = before;
            }
        }
        // JDK 8 makes the trees of the run again when it joins strings, and has no end for some.
        let is_made_again = self.version == JavaVersion::JAVA_8 && operands.len() < count;
        self.nested_run(&operands, &operators, is_made_again);
    }

    fn nested_run(
        &mut self,
        operands: &[Vec<Expr<'_>>],
        operators: &[String],
        is_made_again: bool,
    ) {
        let (last, before) = operands.split_last().expect("a run has operands");
        let Some((operator, operators)) = operators.split_last() else {
            match last.as_slice() {
                [one] => self.expression(*one),
                strings => self.tree("STRING_LITERAL", over(strings), |_| {}),
            }
            return;
        };
        let range = TextRange::new(over(&operands[0]).start(), over(last).end());
        let (start, mut end) = self.range(range.expect("a run has an order"));
        // Only what is after the last operator that is no `+` is made again.
        let is_made_again = is_made_again && operator == "+";
        if is_made_again && ends_in_an_operand(last) {
            end = 0;
        }
        self.tree_at(binary_kind(operator), Some(start), Some(end), |writer| {
            writer.nested_run(before, operators, is_made_again);
            writer.nested_run(std::slice::from_ref(last), &[], false);
        });
    }

    /// Up to JDK 25 the annotations before the type of a method reference are not on the name in it, but
    /// on an `ANNOTATED_TYPE` around the whole type, which ends where the reference does.
    fn annotations_around_a_reference(&mut self, reference: usize) {
        let mut trees = self.records.split_off(reference);
        let written = trees[0].start;
        let place = (1..trees.len())
            .find(|&index| trees[index].kind == "ANNOTATED_TYPE" && trees[index].start == written)
            .filter(|&index| trees[index + 1].start == written)
            .or_else(|| (1..trees.len()).rfind(|&index| trees[index].kind == "ANNOTATED_TYPE"))
            .expect("the name is annotated");
        let depth = trees[place].depth;
        let end = (place + 1..trees.len())
            .find(|&index| {
                trees[index].depth <= depth + 1 && trees[index].kind != "TYPE_ANNOTATION"
            })
            .expect("something is annotated");
        let mut annotations: Vec<_> = trees.drain(place..end).skip(1).collect();
        for tree in &mut trees[place..] {
            if tree.depth <= depth {
                break;
            }
            tree.depth -= 1;
        }
        let start = trees[place].start;
        for tree in &mut trees {
            if tree.start == written {
                tree.start = start;
            }
        }
        let inside = trees[0].depth + 1;
        for tree in &mut trees[1..] {
            tree.depth += 1;
        }
        for annotation in &mut annotations {
            annotation.depth = annotation.depth + inside - depth;
        }
        let around = Tree {
            depth: inside,
            start: if matches!(trees[1].kind, "ARRAY_TYPE" | "MEMBER_SELECT") {
                start
            } else {
                written
            },
            end: trees[0].end,
            kind: "ANNOTATED_TYPE",
        };
        annotations.insert(0, around);
        trees.splice(1..1, annotations);
        self.records.extend(trees);
    }

    fn lambda(&mut self, lambda: LambdaExpr<'_>) {
        let range = lambda.syntax().range();
        self.tree("LAMBDA_EXPRESSION", range, |writer| {
            match lambda.parameters().expect("it has parameters") {
                LambdaParameterList::InferredParameter(parameter) => {
                    writer.inferred_parameter(parameter);
                }
                LambdaParameterList::LambdaParameters(parameters) => {
                    for parameter in parameters.lambda_parameters() {
                        match parameter {
                            LambdaParameter::InferredParameter(it) => writer.inferred_parameter(it),
                            LambdaParameter::Parameter(it) => writer.parameter(it),
                        }
                    }
                }
            }
            match lambda.body().expect("it has a body") {
                LambdaBody::Expr(body) => writer.expression(body),
                // JDK 8 has the block start where the lambda does.
                LambdaBody::Block(block) if writer.version == JavaVersion::JAVA_8 => {
                    let whole = TextRange::new(range.start(), block.syntax().range().end());
                    writer.block_at(whole.expect("it is at the end"), block);
                }
                LambdaBody::Block(block) => writer.block(Some(block)),
            }
        });
    }

    fn inferred_parameter(&mut self, parameter: InferredParameter<'_>) {
        self.tree("VARIABLE", parameter.syntax().range(), |writer| {
            writer.modifiers(None, None);
        });
    }

    /// `<A>this(b)`, whose name starts at the type arguments.
    fn constructor_call(&mut self, call: ConstructorCallExpr<'_>) {
        let range = call.syntax().range();
        let keyword = call.keyword().expect("it has a keyword").range();
        let name = TextRange::new(range.start(), keyword.end()).expect("it is inside");
        self.tree("METHOD_INVOCATION", range, |writer| {
            writer.arguments_of_types(call.type_arguments());
            writer.tree("IDENTIFIER", name, |_| {});
            writer.arguments(call.arguments());
        });
    }

    fn arguments_of_types(&mut self, arguments: Option<TypeArguments<'_>>) {
        if let Some(arguments) = arguments {
            self.type_arguments(arguments);
        }
    }

    /// Writes `a.b(c)[1]` as `a.b(c)` inside it, and so on.
    fn chain(&mut self, chain: ChainExpr<'_>, steps: &[ChainStep<'_>]) {
        let Some((last, before)) = steps.split_last() else {
            match chain.start().expect("a chain has a start") {
                ChainStart::Expr(Expr::LiteralExpr(literal)) => {
                    let start = start_of_negated(chain.syntax());
                    let range = TextRange::new(start, literal.syntax().range().end());
                    let range = range.expect("a chain has an order");
                    self.tree(literal_kind(literal), range, |_| {});
                }
                ChainStart::Expr(expression) => self.expression(expression),
                ChainStart::Type(type_) => self.type_(type_),
                ChainStart::SuperExpr(word) => {
                    self.tree("IDENTIFIER", word.syntax().range(), |_| {});
                }
            }
            return;
        };
        let up_to = |end| {
            TextRange::new(start_of_negated(chain.syntax()), end).expect("a chain has an order")
        };
        let range = up_to(last.syntax().range().end());
        let selected = |writer: &mut Self, end| {
            writer.tree("MEMBER_SELECT", up_to(end), |writer| {
                writer.chain(chain, before);
            });
        };
        match *last {
            ChainStep::FieldStep(_) | ChainStep::ThisStep(_) | ChainStep::SuperStep(_) => {
                selected(self, range.end());
            }
            ChainStep::CallStep(call) => self.tree("METHOD_INVOCATION", range, |writer| {
                writer.arguments_of_types(call.type_arguments());
                selected(
                    writer,
                    call.name().expect("a call has a name").range().end(),
                );
                writer.arguments(call.arguments());
            }),
            ChainStep::ConstructorCallStep(call) => {
                let keyword = token_of(call.syntax(), SyntaxKind::SuperKw).range();
                self.tree("METHOD_INVOCATION", range, |writer| {
                    writer.arguments_of_types(call.type_arguments());
                    selected(writer, keyword.end());
                    writer.arguments(call.arguments());
                });
            }
            ChainStep::IndexStep(index) => self.tree("ARRAY_ACCESS", range, |writer| {
                writer.chain(chain, before);
                writer.expression(index.index().expect("it has an index"));
            }),
            ChainStep::NewStep(step) => {
                let new = step.new_expr().expect("it creates something");
                self.new_object(range, Some((chain, before)), new);
            }
            ChainStep::MethodRefStep(step) => {
                let first = self.records.len();
                self.tree("MEMBER_REFERENCE", range, |writer| {
                    writer.chain(chain, before);
                });
                let is_annotated = chain.syntax().first_token().kind() == SyntaxKind::At;
                if is_annotated && self.version < JavaVersion::JAVA_26 {
                    self.annotations_around_a_reference(first);
                }
                self.depth += 1;
                self.arguments_of_types(step.type_arguments());
                self.depth -= 1;
            }
            ChainStep::PostfixStep(step) => {
                let kind = match step.operator().map(SyntaxToken::kind) {
                    Some(SyntaxKind::PlusPlus) => "POSTFIX_INCREMENT",
                    _ => "POSTFIX_DECREMENT",
                };
                self.tree(kind, range, |writer| writer.chain(chain, before));
            }
        }
    }

    /// `a.new B(c) {}`, with what is before the `.` if there is one.
    fn new_object(
        &mut self,
        range: TextRange,
        outer: Option<(ChainExpr<'_>, &[ChainStep<'_>])>,
        new: NewExpr<'_>,
    ) {
        self.tree("NEW_CLASS", range, |writer| {
            if let Some((chain, before)) = outer {
                writer.chain(chain, before);
            }
            let created = new.created().expect("it has a class");
            let parts: Vec<_> = created.parts().collect();
            // Up to JDK 11 the annotations before a class with a body are the modifiers of the body,
            // unless a `.` comes before the `new`.
            let is_moved = outer.is_none()
                && new.class_body().is_some()
                && writer.version <= JavaVersion::JAVA_11;
            let moved: Vec<_> = parts
                .iter()
                .take(1)
                .filter(|_| is_moved)
                .flat_map(|first| first.annotations())
                .collect();
            if moved.is_empty() {
                writer.class_type(&parts);
            } else {
                writer.class_type_after_annotations(&parts);
            }
            writer.arguments_of_types(new.type_arguments());
            writer.arguments(new.arguments());
            if let Some(body) = new.class_body() {
                let range = body.syntax().range();
                let start = moved.first().map_or(range.start(), |annotation| {
                    annotation.syntax().range().start()
                });
                let range = TextRange::new(start, range.end()).expect("the body is last");
                writer.tree("CLASS", range, |writer| {
                    if let Some(last) = moved.last() {
                        let end = last.syntax().range().end();
                        let range = TextRange::new(start, end).expect("they have an order");
                        writer.tree("MODIFIERS", range, |writer| {
                            for annotation in &moved {
                                writer.type_annotation(*annotation);
                            }
                        });
                    } else {
                        writer.modifiers(None, None);
                    }
                    writer.members(Some(body));
                });
            }
        });
    }

    /// `new int[1][]`. The brackets that hold a length, and without any the first pair, are the new
    /// array's own, and their annotations come last.
    fn new_array(&mut self, new: ArrayCreationExpr<'_>) {
        self.tree("NEW_ARRAY", new.syntax().range(), |writer| {
            let element = new.element().expect("it has elements");
            let lengths: Vec<_> = new.dimension_exprs().collect();
            let mut own: Vec<Vec<_>> = lengths
                .iter()
                .map(|dimension| dimension.annotations().collect())
                .collect();
            let mut others: Vec<Vec<_>> = new
                .dimensions()
                .map(|dimension| dimension.annotations().collect())
                .collect();
            if own.is_empty() {
                own.push(others.remove(0));
            }
            let end = match (new.dimensions().last(), lengths.last()) {
                (Some(last), _) => last.syntax().range().end(),
                (None, Some(last)) => last.syntax().range().end(),
                (None, None) => panic!("a new array has brackets"),
            };
            let range = TextRange::new(element.syntax().range().start(), end);
            writer.array(range.expect("they are after it"), &others, |writer| {
                writer.element_type(element);
            });
            for length in lengths {
                writer.expression(length.length().expect("it has a length"));
            }
            for value in new
                .array_initializer()
                .into_iter()
                .flat_map(ferrocup_java_syntax::ast::ArrayInitializer::values)
            {
                writer.initializer(value);
            }
            for annotation in own.into_iter().flatten() {
                writer.type_annotation(annotation);
            }
        });
    }
}

fn literal_kind(literal: LiteralExpr<'_>) -> &'static str {
    match literal.literal().expect("it has a literal").kind() {
        SyntaxKind::IntLiteral => "INT_LITERAL",
        SyntaxKind::LongLiteral => "LONG_LITERAL",
        SyntaxKind::FloatLiteral => "FLOAT_LITERAL",
        SyntaxKind::DoubleLiteral => "DOUBLE_LITERAL",
        SyntaxKind::CharLiteral => "CHAR_LITERAL",
        SyntaxKind::StringLiteral | SyntaxKind::TextBlock => "STRING_LITERAL",
        SyntaxKind::True | SyntaxKind::False => "BOOLEAN_LITERAL",
        SyntaxKind::Null => "NULL_LITERAL",
        kind => panic!("{kind:?} is no literal"),
    }
}

/// Whether javac has a `-` before a number in the literal itself.
fn is_negated(literal: LiteralExpr<'_>) -> bool {
    let number = literal.literal().expect("it has a literal");
    let is_whole = matches!(
        number.kind(),
        SyntaxKind::IntLiteral | SyntaxKind::LongLiteral
    );
    is_whole && !number.text().starts_with('0')
}

/// Where a chain starts, which for javac is at the `-` when a number is the first thing in it.
fn start_of_negated(chain: SyntaxNode<'_>) -> Offset {
    let start = chain.range().start();
    let Some(ChainStart::Expr(Expr::LiteralExpr(literal))) =
        ChainExpr::cast(chain).and_then(ChainExpr::start)
    else {
        return start;
    };
    let prefix = chain.parent().and_then(PrefixExpr::cast);
    let minus = prefix
        .and_then(PrefixExpr::operator)
        .filter(|operator| operator.kind() == SyntaxKind::Minus && is_negated(literal));
    minus.map_or(start, |minus| minus.range().start())
}

/// Whether a run is the value that an `instanceof` tests.
fn is_inside_test(run: BinaryExpr<'_>, parent: SyntaxNode<'_>) -> bool {
    parent.kind() == SyntaxKind::InstanceofExpr
        && parent.range().start() == run.syntax().range().start()
}

/// Whether the last operand of a `+` is one whose tree ends where that of its own last operand does.
fn ends_in_an_operand(operand: &[Expr<'_>]) -> bool {
    let [operand] = operand else {
        return false;
    };
    match operand {
        Expr::BinaryExpr(_) | Expr::CastExpr(_) => true,
        Expr::PrefixExpr(prefix) => !prefix.operand().is_some_and(|operand| {
            matches!(operand, Expr::LiteralExpr(literal) if is_negated(literal))
                && prefix.operator().map(SyntaxToken::kind) == Some(SyntaxKind::Minus)
        }),
        _ => false,
    }
}

fn is_string(expression: Expr<'_>) -> bool {
    let Expr::LiteralExpr(literal) = expression else {
        return false;
    };
    let kind = literal.literal().map(SyntaxToken::kind);
    matches!(
        kind,
        Some(SyntaxKind::StringLiteral | SyntaxKind::TextBlock)
    )
}

fn over(expressions: &[Expr<'_>]) -> TextRange {
    let (first, last) = (
        expressions[0].syntax().range(),
        expressions[expressions.len() - 1].syntax().range(),
    );
    TextRange::new(first.start(), last.end()).expect("they have an order")
}

fn token_of(node: SyntaxNode<'_>, kind: SyntaxKind) -> SyntaxToken<'_> {
    node.children_with_tokens()
        .filter_map(SyntaxElement::token)
        .find(|token| token.kind() == kind)
        .expect("the node has the token")
}

/// An operator, which may be several tokens, without its Unicode escapes.
fn operator<'t>(text: &SourceText, tokens: impl Iterator<Item = SyntaxToken<'t>>) -> String {
    tokens
        .map(|token| translated(text, token.range()))
        .collect()
}

fn assignment_kind(operator: &str) -> &'static str {
    match operator {
        "=" => "ASSIGNMENT",
        "+=" => "PLUS_ASSIGNMENT",
        "-=" => "MINUS_ASSIGNMENT",
        "*=" => "MULTIPLY_ASSIGNMENT",
        "/=" => "DIVIDE_ASSIGNMENT",
        "%=" => "REMAINDER_ASSIGNMENT",
        "&=" => "AND_ASSIGNMENT",
        "|=" => "OR_ASSIGNMENT",
        "^=" => "XOR_ASSIGNMENT",
        "<<=" => "LEFT_SHIFT_ASSIGNMENT",
        ">>=" => "RIGHT_SHIFT_ASSIGNMENT",
        ">>>=" => "UNSIGNED_RIGHT_SHIFT_ASSIGNMENT",
        _ => panic!("{operator} does not assign"),
    }
}

fn binary_kind(operator: &str) -> &'static str {
    match operator {
        "||" => "CONDITIONAL_OR",
        "&&" => "CONDITIONAL_AND",
        "|" => "OR",
        "^" => "XOR",
        "&" => "AND",
        "==" => "EQUAL_TO",
        "!=" => "NOT_EQUAL_TO",
        "<" => "LESS_THAN",
        ">" => "GREATER_THAN",
        "<=" => "LESS_THAN_EQUAL",
        ">=" => "GREATER_THAN_EQUAL",
        "<<" => "LEFT_SHIFT",
        ">>" => "RIGHT_SHIFT",
        ">>>" => "UNSIGNED_RIGHT_SHIFT",
        "+" => "PLUS",
        "-" => "MINUS",
        "*" => "MULTIPLY",
        "/" => "DIVIDE",
        "%" => "REMAINDER",
        _ => panic!("{operator} does not stand between two operands"),
    }
}
