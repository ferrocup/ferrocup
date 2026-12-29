//! Ferrocup's tree in the terms of javac's.
//!
//! Each rule is what the javac of the version gave for the hand-written inputs.

use ferrocup_java_lexer::units;
use ferrocup_java_syntax::ast::{
    Annotation, AnnotationArgument, AnnotationArguments, Arguments, Block, ClassBody,
    ClassTypePart, CompilationUnit, DefaultValue, Dimension, ElementValue, EnumBody, EnumConstant,
    ExtendsClause, FieldDecl, ImplementsClause, ImportDecl, Member, MethodDecl, Modifiers,
    ModuleDecl, Name, PackageDecl, Parameter, Parameters, PermitsClause, PrimitiveType,
    RecordComponent, RecordDecl, RecordHeader, ThrowsClause, Type, TypeArgument, TypeArguments,
    TypeBound, TypeDecl, TypeParameter, TypeParameters, TypedNode as _, VariableArity,
    VariableInitializer, Wildcard,
};
use ferrocup_java_syntax::{
    NodeId, SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken, SyntaxTree,
};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{SourceText, TextRange};

use crate::answers::{Range, Tree};
use crate::tokens::javac_range;

/// The trees that the version's own javac would give for a file without errors, and those of them that
/// are of a declaration which can have a documentation comment.
pub(crate) fn in_javac_terms(tree: &SyntaxTree) -> (Vec<Tree<'static>>, Vec<Declared>) {
    let mut writer = Writer {
        text: tree.text(),
        version: tree.version(),
        depth: 0,
        records: Vec::new(),
        declared: Vec::new(),
    };
    writer.compilation_unit(CompilationUnit::cast(tree.root()).expect("the root is a file"));
    (writer.records, writer.declared)
}

/// A tree of javac's for a declaration.
#[derive(Clone, Copy)]
pub(crate) struct Declared {
    /// Which of javac's trees it is.
    pub(crate) record: usize,
    pub(crate) node: NodeId,
}

pub(crate) struct Writer<'t> {
    pub(crate) text: &'t SourceText,
    pub(crate) version: JavaVersion,
    /// How many trees are around the next one.
    pub(crate) depth: u32,
    pub(crate) records: Vec<Tree<'static>>,
    declared: Vec<Declared>,
}

impl Writer<'_> {
    pub(crate) fn range(&self, range: TextRange) -> Range {
        javac_range(self.text, range, self.version)
    }

    /// Writes a tree, and the trees that a function writes inside it.
    pub(crate) fn tree(
        &mut self,
        kind: &'static str,
        range: TextRange,
        inside: impl FnOnce(&mut Self),
    ) {
        let (start, end) = self.range(range);
        self.tree_at(kind, Some(start), Some(end), inside);
    }

    /// Writes a tree that javac gives a place of its own to, or none.
    pub(crate) fn tree_at(
        &mut self,
        kind: &'static str,
        start: Option<u32>,
        end: Option<u32>,
        inside: impl FnOnce(&mut Self),
    ) {
        self.records.push(Tree {
            depth: self.depth,
            start,
            end,
            kind,
        });
        self.depth += 1;
        inside(self);
        self.depth -= 1;
    }

    /// Notes that the last tree written is that of a declaration.
    pub(crate) fn declares(&mut self, node: SyntaxNode<'_>) {
        self.declared.push(Declared {
            record: self.records.len() - 1,
            node: node.id(),
        });
    }

    fn compilation_unit(&mut self, unit: CompilationUnit<'_>) {
        self.records.push(Tree {
            depth: 0,
            start: None,
            end: None,
            kind: "COMPILATION_UNIT",
        });
        self.depth = 1;
        if let Some(package) = unit.package_decl() {
            self.package(package);
        }
        for import in unit.import_decls() {
            self.import(import);
        }
        let elements: Vec<_> = unit
            .syntax()
            .children_with_tokens()
            .filter(|element| match element {
                SyntaxElement::Node(_) => true,
                SyntaxElement::Token(token) => token.kind() == SyntaxKind::Semi,
            })
            .collect();
        let is_semicolon = |element: &&SyntaxElement<'_>| element.kind() == SyntaxKind::Semi;
        let first = if self.version <= JavaVersion::JAVA_20 {
            // A `;` on its own is a declaration, which imports cannot stand after. javac gives what
            // is left from the first one on once more, among the declarations.
            elements
                .iter()
                .position(|element| is_semicolon(&element) || is_declaration(element))
        } else {
            // A `;` is one only in a file that has another declaration.
            elements.iter().any(is_declaration).then(|| {
                let is_import = |element| !is_semicolon(&element) && !is_declaration(element);
                elements
                    .iter()
                    .rposition(is_import)
                    .map_or(0, |last| last + 1)
            })
        };
        self.declarations(&elements, first.unwrap_or(elements.len()));
        let last = if self.version <= JavaVersion::JAVA_20 || first.is_some() {
            elements.last()
        } else {
            // The file ends where its last import does.
            let mut nodes = elements.iter().filter(|element| !is_semicolon(element));
            nodes.next_back().or(elements.last())
        };
        let has_module = unit.module_decls().next().is_some();
        let file = &mut self.records[0];
        if let (Some(first), Some(last)) = (elements.first(), last) {
            file.start = Some(javac_range(self.text, first.range(), self.version).0);
            file.end = Some(javac_range(self.text, last.range(), self.version).1);
            let is_compact =
                unit.field_decls().next().is_some() || unit.method_decls().next().is_some();
            if is_compact && self.version == JavaVersion::JAVA_25 {
                file.end = None;
            }
            if has_module && self.version <= JavaVersion::JAVA_25 {
                // It ends with its module.
                file.end = Some(end_of_file(unit.syntax().tree()));
            }
        } else {
            // A file with nothing in it starts at its end, and ends at its start.
            file.start = Some(end_of_file(unit.syntax().tree()));
            file.end = Some(0);
        }
    }

    /// The declarations of a file, which start at an index. With a field or a method in it, it is all in a class that has no text of
    /// its own (JLS 8.1.8), and no `;` has a tree.
    fn declarations(&mut self, elements: &[SyntaxElement<'_>], first: usize) {
        let elements_from = elements.get(first..).unwrap_or_default();
        let nodes = elements_from.iter().filter_map(|element| element.node());
        let members: Vec<_> = nodes.filter_map(Member::cast).collect();
        let is_compact = |member: &Member<'_>| !matches!(member, Member::TypeDecl(_));
        if members.iter().any(is_compact) {
            let start = self.range(members[0].syntax().range()).0;
            let end = self.range(elements[elements.len() - 1].range()).1;
            // JDK 25 gives it no end.
            let end = (self.version != JavaVersion::JAVA_25).then_some(end);
            self.tree_at("CLASS", Some(start), end, |writer| {
                writer.modifiers(None, None);
                for member in members {
                    writer.member(member);
                }
            });
            return;
        }
        let mut is_after_declaration = false;
        for (index, element) in elements.iter().enumerate().skip(first) {
            if let Some(import) = element.node().and_then(ImportDecl::cast) {
                self.import(import);
            } else if let Some(module) = element.node().and_then(ModuleDecl::cast) {
                self.module(module);
            } else if let Some(declaration) = element.node().and_then(TypeDecl::cast) {
                self.declaration(declaration);
                is_after_declaration = true;
            } else if matches!(self.version.number(), 21 | 22) && !is_after_declaration {
                // JDK 21 and 22 end one before the first declaration where the token before it ends.
                let (start, _) = self.range(element.range());
                let end = index.checked_sub(1).map_or(0, |before| {
                    javac_range(self.text, elements[before].range(), self.version).1
                });
                self.tree_at("EMPTY_STATEMENT", Some(start), Some(end), |_| {});
            } else {
                self.tree("EMPTY_STATEMENT", element.range(), |_| {});
            }
        }
    }

    pub(crate) fn declaration(&mut self, declaration: TypeDecl<'_>) {
        let (kind, parts) = match declaration {
            TypeDecl::ClassDecl(class) => (
                "CLASS",
                Header {
                    modifiers: class.modifiers(),
                    parameters: class.type_parameters(),
                    extends: class.extends_clause(),
                    implements: class.implements_clause(),
                    permits: class.permits_clause(),
                    body: class.class_body(),
                    ..Header::default()
                },
            ),
            TypeDecl::InterfaceDecl(interface) => (
                "INTERFACE",
                Header {
                    modifiers: interface.modifiers(),
                    parameters: interface.type_parameters(),
                    extends: interface.extends_clause(),
                    permits: interface.permits_clause(),
                    body: interface.class_body(),
                    ..Header::default()
                },
            ),
            TypeDecl::EnumDecl(enumeration) => (
                "ENUM",
                Header {
                    modifiers: enumeration.modifiers(),
                    implements: enumeration.implements_clause(),
                    constants: enumeration.enum_body(),
                    ..Header::default()
                },
            ),
            TypeDecl::RecordDecl(record) => (
                "RECORD",
                Header {
                    modifiers: record.modifiers(),
                    parameters: record.type_parameters(),
                    implements: record.implements_clause(),
                    components: record.record_header(),
                    body: record.class_body(),
                    ..Header::default()
                },
            ),
            TypeDecl::AnnotationInterfaceDecl(interface) => (
                "ANNOTATION_TYPE",
                Header {
                    modifiers: interface.modifiers(),
                    at: interface
                        .syntax()
                        .children_with_tokens()
                        .find(|element| element.kind() == SyntaxKind::At)
                        .map(SyntaxElement::range),
                    parameters: interface.type_parameters(),
                    extends: interface.extends_clause(),
                    permits: interface.permits_clause(),
                    body: interface.class_body(),
                    ..Header::default()
                },
            ),
        };
        self.tree(kind, declaration.syntax().range(), |writer| {
            writer.declares(declaration.syntax());
            writer.header(&parts);
        });
    }

    fn header(&mut self, header: &Header<'_>) {
        self.modifiers(header.modifiers, header.at);
        self.type_parameters(header.parameters);
        for extended in header.extends.into_iter().flat_map(ExtendsClause::types) {
            self.type_(extended);
        }
        let implemented = header.implements.into_iter();
        for implemented in implemented.flat_map(ImplementsClause::types) {
            self.type_(implemented);
        }
        for permitted in header.permits.into_iter().flat_map(PermitsClause::names) {
            self.name(permitted);
        }
        let components = header.components.into_iter();
        for component in components.flat_map(RecordHeader::record_components) {
            self.component(component);
        }
        for constant in header
            .constants
            .into_iter()
            .flat_map(EnumBody::enum_constants)
        {
            self.constant(constant);
        }
        for member in header.constants.into_iter().flat_map(EnumBody::members) {
            self.member(member);
        }
        self.members(header.body);
    }

    pub(crate) fn members(&mut self, body: Option<ClassBody<'_>>) {
        for member in body.into_iter().flat_map(ClassBody::members) {
            self.member(member);
        }
    }

    fn member(&mut self, member: Member<'_>) {
        match member {
            Member::TypeDecl(declaration) => self.declaration(declaration),
            Member::FieldDecl(field) => self.field(field),
            Member::MethodDecl(method) => self.method(method),
            Member::ConstructorDecl(constructor) => {
                self.tree("METHOD", constructor.syntax().range(), |writer| {
                    writer.declares(constructor.syntax());
                    let parameters = constructor.type_parameters();
                    writer.method_modifiers(constructor.modifiers(), parameters, &[]);
                    writer.type_parameters(parameters);
                    writer.parameters(constructor.parameters());
                    writer.throws(constructor.throws_clause());
                    writer.block(constructor.block());
                    writer.default_value(constructor.default_value());
                });
            }
            Member::CompactConstructorDecl(constructor) => {
                self.tree("METHOD", constructor.syntax().range(), |writer| {
                    writer.declares(constructor.syntax());
                    let parameters = constructor.type_parameters();
                    writer.method_modifiers(constructor.modifiers(), parameters, &[]);
                    writer.type_parameters(parameters);
                    let record = constructor.syntax().parent().and_then(SyntaxNode::parent);
                    let header = record
                        .and_then(RecordDecl::cast)
                        .and_then(RecordDecl::record_header);
                    for component in header.into_iter().flat_map(RecordHeader::record_components) {
                        writer.copied_component(component);
                    }
                    writer.block(constructor.block());
                });
            }
            // The `static` before the block has no tree of its own.
            Member::Initializer(initializer) => {
                let block = initializer.block().expect("an initializer has a block");
                self.block_at(initializer.syntax().range(), block);
            }
        }
    }

    /// The parameter that javac makes for a component of a record in a constructor without a header. It
    /// has the places of the component, but for where it ends.
    fn copied_component(&mut self, component: RecordComponent<'_>) {
        let first = self.records.len();
        self.component(component);
        // Up to JDK 26 what is inside it has its ends.
        let without_ends = if self.version >= JavaVersion::JAVA_27 {
            self.records.len()
        } else {
            first + 1
        };
        for copied in &mut self.records[first..without_ends] {
            copied.end = None;
        }
        // The variable and its modifiers start at the last annotation there.
        let annotations = component
            .modifiers()
            .into_iter()
            .flat_map(Modifiers::annotations);
        if self.version >= JavaVersion::JAVA_27
            && let Some(last) = annotations.last()
        {
            let (start, _) = self.range(last.syntax().range());
            for copied in &mut self.records[first..first + 2] {
                copied.start = Some(start);
            }
        }
    }

    /// `int a, b = 1;`: a variable for each, from the start of the declaration to the `,` or the `;`
    /// after it, with the modifiers and the type of the whole declaration.
    fn field(&mut self, field: FieldDecl<'_>) {
        let declared = field.declared_type().expect("a field has a type");
        let start = field.syntax().range().start();
        let ends: Vec<_> = field
            .syntax()
            .children_with_tokens()
            .filter(|child| matches!(child.kind(), SyntaxKind::Comma | SyntaxKind::Semi))
            .map(|child| child.range().end())
            .collect();
        let variables: Vec<_> = field.variable_declarators().collect();
        assert_eq!(ends.len(), variables.len());
        for (variable, end) in variables.into_iter().zip(ends) {
            let range = TextRange::new(start, end).expect("a field has an order");
            self.tree("VARIABLE", range, |writer| {
                writer.declares(field.syntax());
                writer.modifiers(field.modifiers(), None);
                writer.type_of_variable(declared, variable.dimensions().collect());
                if let Some(initializer) = variable.initializer() {
                    writer.initializer(initializer);
                }
            });
        }
    }

    /// The type of a field or of a local variable. javac takes a word such as `var` before brackets with an annotation for
    /// a type that is inferred, where it does not refuse it.
    pub(crate) fn type_of_variable(&mut self, type_: Type<'_>, dimensions: Vec<Dimension<'_>>) {
        let word = type_.syntax().first_token();
        let first = match (word.kind(), word.text()) {
            (SyntaxKind::VarKw, _) | (SyntaxKind::Identifier, "var") => JavaVersion::JAVA_10,
            (SyntaxKind::Identifier, "yield") => JavaVersion::JAVA_14,
            (SyntaxKind::Identifier, "record") => JavaVersion::JAVA_16,
            _ => return self.type_with(type_, None, dimensions),
        };
        let is_alone = match type_ {
            Type::VarType(_) => true,
            // The words that need no brackets are only taken so in a block.
            Type::ClassType(class) => {
                self.version < JavaVersion::JAVA_17 && class.syntax().last_token() == word
            }
            Type::ArrayType(array) => matches!(array.element(), Some(Type::ClassType(class))
                if class.syntax().last_token() == word),
            _ => false,
        };
        if !is_alone || self.version < first {
            self.type_with(type_, None, dimensions);
        } else if self.version >= JavaVersion::JAVA_27 {
            let range = type_.syntax().range();
            let end = dimensions
                .last()
                .map_or(range.end(), |last| last.syntax().range().end());
            let range = TextRange::new(range.start(), end).expect("the brackets are after it");
            self.tree("VAR_TYPE", range, |_| {});
        }
    }

    pub(crate) fn initializer(&mut self, initializer: VariableInitializer<'_>) {
        match initializer {
            VariableInitializer::Expr(expression) => self.expression(expression),
            VariableInitializer::ArrayInitializer(array) => {
                self.tree("NEW_ARRAY", array.syntax().range(), |writer| {
                    for value in array.values() {
                        writer.initializer(value);
                    }
                });
            }
        }
    }

    fn method(&mut self, method: MethodDecl<'_>) {
        self.tree("METHOD", method.syntax().range(), |writer| {
            writer.declares(method.syntax());
            let parameters = method.type_parameters();
            let annotations: Vec<_> = method.annotations().collect();
            writer.method_modifiers(method.modifiers(), parameters, &annotations);
            let returned = method.return_type().expect("a method has a type");
            writer.type_with(returned, None, method.dimensions().collect());
            writer.type_parameters(parameters);
            writer.parameters(method.parameters());
            writer.throws(method.throws_clause());
            writer.block(method.block());
            writer.default_value(method.default_value());
        });
    }

    fn default_value(&mut self, default: Option<DefaultValue<'_>>) {
        if let Some(default) = default {
            self.element_value(default.value().expect("a default has a value"));
        }
    }

    /// The modifiers of a method, with the annotations after its type parameters. A method that has no
    /// modifiers before its type parameters has an empty range for them where it starts.
    fn method_modifiers(
        &mut self,
        modifiers: Option<Modifiers<'_>>,
        parameters: Option<TypeParameters<'_>>,
        annotations: &[Annotation<'_>],
    ) {
        let around = parameters.and_then(|parameters| parameters.syntax().parent()?.parent());
        let is_outside = around.is_some_and(|node| node.kind() == SyntaxKind::CompilationUnit);
        let has_ends = !is_outside || self.version >= JavaVersion::JAVA_27;
        if let (None, Some(parameters)) = (modifiers, parameters) {
            let (start, _) = self.range(parameters.syntax().range());
            // JDK 25 and 26 give it no end outside a class, or that of the last annotation.
            let last = annotations.last();
            let end = if has_ends {
                Some(start)
            } else {
                last.map(|last| self.range(last.syntax().range()).1)
            };
            self.tree_at("MODIFIERS", Some(start), end, |_| {});
        } else {
            self.modifiers(modifiers, None);
        }
        self.depth += 1;
        if is_outside {
            // There javac has them twice, and up to JDK 26 the first ones have no ends.
            let first = self.records.len();
            for annotation in annotations {
                self.annotation(*annotation);
            }
            if !has_ends {
                for copied in &mut self.records[first..] {
                    copied.end = None;
                }
            }
        }
        for annotation in annotations {
            self.annotation(*annotation);
        }
        self.depth -= 1;
    }

    fn type_parameters(&mut self, parameters: Option<TypeParameters<'_>>) {
        let parameters = parameters.into_iter();
        for parameter in parameters.flat_map(TypeParameters::type_parameters) {
            self.type_parameter(parameter);
        }
    }

    /// The parameters of a method, with the receiver after the others.
    fn parameters(&mut self, parameters: Option<Parameters<'_>>) {
        let parameters = parameters.expect("a method has parameters");
        for parameter in parameters.parameters() {
            self.parameter(parameter);
        }
        let Some(receiver) = parameters.receiver_parameter() else {
            return;
        };
        self.tree("VARIABLE", receiver.syntax().range(), |writer| {
            writer.modifiers(receiver.modifiers(), None);
            writer.type_(receiver.declared_type().expect("a receiver has a type"));
            let this = receiver.syntax().last_token().range();
            let Some(name) = receiver.name() else {
                writer.tree("IDENTIFIER", this, |_| {});
                return;
            };
            let range = TextRange::new(name.syntax().range().start(), this.end());
            writer.tree(
                "MEMBER_SELECT",
                range.expect("a name is before it"),
                |writer| {
                    writer.name(name);
                },
            );
        });
    }

    /// A parameter of a method or a lambda, with its type.
    pub(crate) fn parameter(&mut self, parameter: Parameter<'_>) {
        let declared = parameter.declared_type().expect("a parameter has a type");
        let mut range = parameter.syntax().range();
        if let Type::VarType(var) = declared
            && self.version < JavaVersion::JAVA_26
        {
            // It starts at the `var`, whatever modifiers it has.
            let start = var.syntax().range().start();
            range = TextRange::new(start, range.end()).expect("the modifiers are before it");
        }
        self.tree("VARIABLE", range, |writer| {
            writer.modifiers(parameter.modifiers(), None);
            let dimensions = parameter.dimensions().collect();
            if let Type::VarType(_) = declared {
                writer.type_of_variable(declared, dimensions);
            } else {
                writer.type_with(declared, parameter.variable_arity(), dimensions);
            }
        });
    }

    fn throws(&mut self, throws: Option<ThrowsClause<'_>>) {
        for thrown in throws.into_iter().flat_map(ThrowsClause::types) {
            self.class_type(&thrown.parts().collect::<Vec<_>>());
        }
    }

    pub(crate) fn block(&mut self, block: Option<Block<'_>>) {
        if let Some(block) = block {
            self.block_at(block.syntax().range(), block);
        }
    }

    pub(crate) fn block_at(&mut self, range: TextRange, block: Block<'_>) {
        self.tree("BLOCK", range, |writer| {
            for statement in block.stmts() {
                writer.statement(statement);
            }
        });
    }

    /// The modifiers of a declaration, which have a tree even where there are none. The `@` of an
    /// `@interface` is one.
    pub(crate) fn modifiers(&mut self, modifiers: Option<Modifiers<'_>>, at: Option<TextRange>) {
        let written = modifiers.map(|modifiers| modifiers.syntax().range());
        let first = written.or(at).map(|range| self.range(range).0);
        let last = at.or(written).map(|range| self.range(range).1);
        self.tree_at("MODIFIERS", first, last, |writer| {
            for annotation in modifiers.into_iter().flat_map(Modifiers::annotations) {
                writer.annotation(annotation);
            }
        });
    }

    fn component(&mut self, component: RecordComponent<'_>) {
        self.tree("VARIABLE", component.syntax().range(), |writer| {
            writer.modifiers(component.modifiers(), None);
            let declared = component.declared_type().expect("a component has a type");
            let dimensions = component.dimensions().collect();
            writer.type_with(declared, component.variable_arity(), dimensions);
        });
    }

    /// `A` in an enum: a variable that javac gives a type and a value of its own making, both of the
    /// enum. Neither has an end that is in the text.
    fn constant(&mut self, constant: EnumConstant<'_>) {
        let name = constant.name().expect("a constant has a name").range();
        let (start, _) = self.range(name);
        self.tree("VARIABLE", constant.syntax().range(), |writer| {
            writer.declares(constant.syntax());
            writer.modifiers(constant.modifiers(), None);
            writer.tree_at("IDENTIFIER", Some(start), None, |_| {});
            let arguments = constant.arguments();
            let body = constant.class_body();
            let is_written =
                body.is_some() || arguments.is_some_and(|list| list.exprs().next().is_some());
            let created = arguments
                .map(|list| list.syntax().range())
                .or(body.map(|body| body.syntax().range()));
            let (from, to) = match created {
                Some(created) if is_written => {
                    let (from, _) = writer.range(created);
                    let (_, to) = writer.range(constant.syntax().range());
                    (from, Some(to))
                }
                _ => (start, None),
            };
            writer.tree_at("NEW_CLASS", Some(from), to, |writer| {
                writer.tree_at("IDENTIFIER", Some(start), None, |_| {});
                writer.arguments(arguments);
                if let Some(body) = body {
                    let (_, end) = writer.range(body.syntax().range());
                    writer.tree_at("ENUM", Some(start), Some(end), |writer| {
                        writer.modifiers(None, None);
                        writer.members(Some(body));
                    });
                }
            });
        });
    }

    pub(crate) fn arguments(&mut self, arguments: Option<Arguments<'_>>) {
        for argument in arguments.into_iter().flat_map(Arguments::exprs) {
            self.expression(argument);
        }
    }

    fn type_parameter(&mut self, parameter: TypeParameter<'_>) {
        self.tree("TYPE_PARAMETER", parameter.syntax().range(), |writer| {
            for annotation in parameter.annotations() {
                writer.type_annotation(annotation);
            }
            for bound in parameter
                .type_bound()
                .into_iter()
                .flat_map(TypeBound::types)
            {
                writer.type_(bound);
            }
        });
    }

    pub(crate) fn type_(&mut self, type_: Type<'_>) {
        self.variable_type(type_, None);
    }

    /// The type of a variable or of a method that has more brackets after its name. Those are outside
    /// the ones of the type.
    pub(crate) fn type_with(
        &mut self,
        type_: Type<'_>,
        arity: Option<VariableArity<'_>>,
        dimensions: Vec<Dimension<'_>>,
    ) {
        self.brackets(type_.syntax().range(), dimensions, |writer| {
            writer.variable_type(type_, arity);
        });
    }

    /// The brackets after a name, around the type before it.
    pub(crate) fn brackets(
        &mut self,
        type_: TextRange,
        dimensions: Vec<Dimension<'_>>,
        inside: impl FnOnce(&mut Self),
    ) {
        let Some(last) = dimensions.last() else {
            inside(self);
            return;
        };
        let range = TextRange::new(type_.start(), last.syntax().range().end())
            .expect("the brackets are after the type");
        let layers: Vec<Vec<_>> = dimensions
            .into_iter()
            .map(|dimension| dimension.annotations().collect())
            .collect();
        self.array(range, &layers, inside);
    }

    /// The type of a variable, for which a `...` is one more pair of brackets inside all others.
    fn variable_type(&mut self, type_: Type<'_>, arity: Option<VariableArity<'_>>) {
        let (element, dimensions) = match type_ {
            Type::ArrayType(array) => (
                array.element().expect("an array has elements"),
                array.dimensions().collect(),
            ),
            _ => (type_, Vec::new()),
        };
        let written = type_.syntax().range();
        let layers: Vec<Vec<_>> = dimensions
            .into_iter()
            .map(|dimension: Dimension<'_>| dimension.annotations().collect())
            .collect();
        let Some(arity) = arity else {
            self.array(written, &layers, |writer| writer.element_type(element));
            return;
        };
        let up_to =
            |end| TextRange::new(written.start(), end).expect("the dots are after the type");
        let whole = up_to(arity.syntax().range().end());
        let annotations: Vec<_> = arity.annotations().collect();
        // javac ends what is around the dots, and what is alone inside them, before the dots, but
        // with their annotations.
        let before_dots = annotations
            .last()
            .map_or(written, |last| up_to(last.syntax().range().end()));
        let outermost = self.records.len();
        self.array(before_dots, &layers, |writer| {
            writer.array(whole, &[annotations], |writer| {
                let inside = writer.records.len();
                writer.element_type(element);
                if layers.is_empty() {
                    writer.records[inside].end = Some(writer.range(before_dots).1);
                }
            });
        });
        // From JDK 17 on the outermost ends where the dots do.
        if self.version >= JavaVersion::JAVA_17 {
            self.records[outermost].end = Some(self.range(whole).1);
        }
    }

    /// An array with the annotations of each pair of brackets, of which the first is the outermost.
    pub(crate) fn array(
        &mut self,
        range: TextRange,
        layers: &[Vec<Annotation<'_>>],
        element: impl FnOnce(&mut Self),
    ) {
        let depth = self.depth;
        for annotations in layers {
            if !annotations.is_empty() {
                self.tree("ANNOTATED_TYPE", range, |_| {});
                self.depth += 1;
                for annotation in annotations {
                    self.type_annotation(*annotation);
                }
            }
            self.tree("ARRAY_TYPE", range, |_| {});
            self.depth += 1;
        }
        element(self);
        self.depth = depth;
    }

    /// Writes a type, and the annotations it has around it.
    fn annotated(
        &mut self,
        range: TextRange,
        annotations: &[Annotation<'_>],
        inside: impl FnOnce(&mut Self),
    ) {
        if annotations.is_empty() {
            inside(self);
            return;
        }
        self.tree("ANNOTATED_TYPE", range, |writer| {
            for annotation in annotations {
                writer.type_annotation(*annotation);
            }
            inside(writer);
        });
    }

    pub(crate) fn element_type(&mut self, type_: Type<'_>) {
        match type_ {
            Type::PrimitiveType(primitive) => self.primitive(primitive),
            Type::VoidType(void) => {
                let word = void.syntax().last_token().range();
                let annotations: Vec<_> = void.annotations().collect();
                self.annotated(void.syntax().range(), &annotations, |writer| {
                    writer.tree("PRIMITIVE_TYPE", word, |_| {});
                });
            }
            Type::VarType(_) => panic!("it is the type of a local variable"),
            Type::ClassType(class) => self.class_type(&class.parts().collect::<Vec<_>>()),
            Type::ArrayType(_) => panic!("the elements of an array are no array"),
        }
    }

    fn primitive(&mut self, primitive: PrimitiveType<'_>) {
        let word = primitive.keyword().expect("it has a keyword").range();
        let annotations: Vec<_> = primitive.annotations().collect();
        self.annotated(primitive.syntax().range(), &annotations, |writer| {
            writer.tree("PRIMITIVE_TYPE", word, |_| {});
        });
    }

    /// Writes `a.b.C` as `a.b` inside it and `a` inside that. Each may have type arguments.
    pub(crate) fn class_type(&mut self, parts: &[ClassTypePart<'_>]) {
        self.class_type_from(parts, true);
    }

    /// The same without the annotations before the first name.
    pub(crate) fn class_type_after_annotations(&mut self, parts: &[ClassTypePart<'_>]) {
        self.class_type_from(parts, false);
    }

    fn class_type_from(&mut self, parts: &[ClassTypePart<'_>], has_first_annotations: bool) {
        let ((first, _), (last, before)) = (
            parts.split_first().expect("a class has a name"),
            parts.split_last().expect("a class has a name"),
        );
        let start = if has_first_annotations {
            first.syntax().range().start()
        } else {
            first.name().expect("a part has a name").range().start()
        };
        let name = last.name().expect("a part has a name").range();
        let up_to = |end| TextRange::new(start, end).expect("a type has an order");
        let annotations: Vec<_> = last
            .annotations()
            .filter(|_| has_first_annotations || !before.is_empty())
            .collect();
        let without_arguments = |writer: &mut Self| {
            writer.annotated(up_to(name.end()), &annotations, |writer| {
                if before.is_empty() {
                    writer.tree("IDENTIFIER", name, |_| {});
                } else {
                    writer.tree("MEMBER_SELECT", up_to(name.end()), |writer| {
                        writer.class_type_from(before, has_first_annotations);
                    });
                }
            });
        };
        let Some(arguments) = last.type_arguments() else {
            without_arguments(self);
            return;
        };
        let range = up_to(last.syntax().range().end());
        self.tree("PARAMETERIZED_TYPE", range, |writer| {
            without_arguments(writer);
            writer.type_arguments(arguments);
        });
    }

    pub(crate) fn type_arguments(&mut self, arguments: TypeArguments<'_>) {
        for argument in arguments.arguments() {
            match argument {
                TypeArgument::Type(type_) => self.type_(type_),
                TypeArgument::Wildcard(wildcard) => self.wildcard(wildcard),
            }
        }
    }

    fn wildcard(&mut self, wildcard: Wildcard<'_>) {
        let annotations: Vec<_> = wildcard.annotations().collect();
        let range = wildcard.syntax().range();
        let kind = match wildcard.bound_kw().map(SyntaxToken::kind) {
            None => "UNBOUNDED_WILDCARD",
            Some(SyntaxKind::ExtendsKw) => "EXTENDS_WILDCARD",
            Some(_) => "SUPER_WILDCARD",
        };
        let question = wildcard
            .syntax()
            .children_with_tokens()
            .find(|element| element.kind() == SyntaxKind::Question)
            .expect("a wildcard has a question mark")
            .range()
            .start();
        let bare = TextRange::new(question, range.end()).expect("a wildcard has an order");
        self.annotated(range, &annotations, |writer| {
            writer.tree(kind, bare, |writer| {
                if let Some(bound) = wildcard.bound() {
                    writer.type_(bound);
                }
            });
        });
    }

    pub(crate) fn type_annotation(&mut self, annotation: Annotation<'_>) {
        self.annotation_as("TYPE_ANNOTATION", annotation);
    }

    fn package(&mut self, package: PackageDecl<'_>) {
        let name = package.name().expect("a package without errors has a name");
        let inside = |writer: &mut Self| {
            // Without a tree of its own, the package is documented by that of the file.
            writer.declares(package.syntax());
            for annotation in package.annotations() {
                writer.annotation(annotation);
            }
            writer.name(name);
        };
        // JDK 8 has no tree for a package.
        if self.version == JavaVersion::JAVA_8 {
            inside(self);
        } else {
            self.tree("PACKAGE", package.syntax().range(), inside);
        }
    }

    fn import(&mut self, import: ImportDecl<'_>) {
        let name = import.name().expect("an import without errors has a name");
        self.tree("IMPORT", import.syntax().range(), |writer| {
            if let Some(star) = import.star() {
                // The `*` is one more name after a dot.
                let range = TextRange::new(name.syntax().range().start(), star.range().end())
                    .expect("the star is after the name");
                writer.tree("MEMBER_SELECT", range, |writer| writer.name(name));
            } else {
                writer.name(name);
            }
        });
    }

    pub(crate) fn annotation(&mut self, annotation: Annotation<'_>) {
        self.annotation_as("ANNOTATION", annotation);
    }

    /// Writes an annotation, which javac calls something else on a type than on a declaration.
    fn annotation_as(&mut self, kind: &'static str, annotation: Annotation<'_>) {
        let name = annotation
            .name()
            .expect("an annotation without errors has a name");
        self.tree(kind, annotation.syntax().range(), |writer| {
            writer.name(name);
            let arguments = annotation.annotation_arguments().into_iter();
            for argument in arguments.flat_map(AnnotationArguments::arguments) {
                match argument {
                    AnnotationArgument::ElementValue(value) => writer.element_value(value),
                    AnnotationArgument::ElementPair(pair) => {
                        writer.tree("ASSIGNMENT", pair.syntax().range(), |writer| {
                            writer.identifier(pair.name().expect("a pair has a name"));
                            writer.element_value(pair.value().expect("a pair has a value"));
                        });
                    }
                }
            }
        });
    }

    fn element_value(&mut self, value: ElementValue<'_>) {
        match value {
            ElementValue::Expr(expression) => self.expression(expression),
            ElementValue::Annotation(annotation) => self.annotation(annotation),
            ElementValue::ElementArray(array) => {
                self.tree("NEW_ARRAY", array.syntax().range(), |writer| {
                    for value in array.values() {
                        writer.element_value(value);
                    }
                });
            }
        }
    }

    pub(crate) fn identifier(&mut self, name: SyntaxToken<'_>) {
        self.tree("IDENTIFIER", name.range(), |_| {});
    }

    /// Writes `a.b.c` as `a.b` inside it and `a` inside that.
    pub(crate) fn name(&mut self, name: Name<'_>) {
        let depth = self.depth;
        let parts: Vec<_> = name.parts().collect();
        let start = name.syntax().range().start();
        for (index, part) in parts.iter().enumerate().rev() {
            let range = TextRange::new(start, part.range().end()).expect("a name has an order");
            let kind = if index == 0 {
                "IDENTIFIER"
            } else {
                "MEMBER_SELECT"
            };
            self.tree(kind, range, |_| {});
            self.depth += 1;
        }
        self.depth = depth;
    }
}

/// What a declaration of a type has, whichever it is.
#[derive(Default)]
struct Header<'t> {
    modifiers: Option<Modifiers<'t>>,
    /// The `@` of an `@interface`.
    at: Option<TextRange>,
    parameters: Option<TypeParameters<'t>>,
    extends: Option<ExtendsClause<'t>>,
    implements: Option<ImplementsClause<'t>>,
    permits: Option<PermitsClause<'t>>,
    components: Option<RecordHeader<'t>>,
    constants: Option<EnumBody<'t>>,
    body: Option<ClassBody<'t>>,
}

fn is_declaration(element: &SyntaxElement<'_>) -> bool {
    let node = element.node();
    node.and_then(Member::cast).is_some() || node.and_then(ModuleDecl::cast).is_some()
}

/// Where javac has the end of a file. From JDK 16 on a Ctrl-Z that ends the file is no part of it,
/// unless it is in a comment.
pub(crate) fn end_of_file(tree: &SyntaxTree) -> u32 {
    let text = tree.text();
    let end = tree.root().last_token().range();
    let ctrl_z = tree
        .tokens()
        .rfind(|token| token.kind() != SyntaxKind::Eof)
        .filter(|token| token.kind() == SyntaxKind::Whitespace)
        .and_then(|token| units(text, token.range())?.last())
        .filter(|unit| unit.is('\u{1A}'));
    // JDK 9 to 15 leave it out where a module ends.
    let mut nodes = tree.root().children();
    let has_module = nodes.any(|node| node.kind() == SyntaxKind::ModuleDecl);
    let range = match ctrl_z {
        Some(unit) if has_module || tree.version() >= JavaVersion::JAVA_16 => unit.range,
        _ => end,
    };
    javac_range(text, range, tree.version()).0
}
