//! Ferrocup's module declarations in the terms of javac's (JLS 7.7).

use ferrocup_java_syntax::SyntaxKind;
use ferrocup_java_syntax::ast::{ModuleDecl, ModuleDirective, Name, TypedNode as _};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::TextRange;

use crate::trees::{Writer, end_of_file};

impl Writer<'_> {
    pub(crate) fn module(&mut self, module: ModuleDecl<'_>) {
        let node = module.syntax();
        // It starts at its first annotation, and never at `open`.
        let start = module.modifiers().map_or_else(
            || {
                let mut tokens = node.tokens();
                let word = tokens.find(|token| token.kind() == SyntaxKind::ModuleKw);
                word.expect("it has the word").range().start()
            },
            |modifiers| modifiers.syntax().range().start(),
        );
        let range = TextRange::new(start, node.range().end()).expect("it ends after it starts");
        let (start, mut end) = self.range(range);
        if self.version <= JavaVersion::JAVA_25 {
            // It goes on to the end of the file.
            end = end_of_file(node.tree());
        }
        self.tree_at("MODULE", Some(start), Some(end), |writer| {
            writer.declares(node);
            for annotation in module
                .modifiers()
                .into_iter()
                .flat_map(ferrocup_java_syntax::ast::Modifiers::annotations)
            {
                writer.annotation(annotation);
            }
            writer.name(module.name().expect("it has a name"));
            let body = module.module_body().expect("it has a body");
            for directive in body.module_directives() {
                writer.directive(directive);
            }
        });
    }

    fn directive(&mut self, directive: ModuleDirective<'_>) {
        let (kind, name, others): (_, _, Vec<Name<'_>>) = match directive {
            ModuleDirective::RequiresDirective(it) => ("REQUIRES", it.name(), Vec::new()),
            ModuleDirective::ExportsDirective(it) => {
                let to = it
                    .to_clause()
                    .into_iter()
                    .flat_map(ferrocup_java_syntax::ast::ToClause::names);
                ("EXPORTS", it.name(), to.collect())
            }
            ModuleDirective::OpensDirective(it) => {
                let to = it
                    .to_clause()
                    .into_iter()
                    .flat_map(ferrocup_java_syntax::ast::ToClause::names);
                ("OPENS", it.name(), to.collect())
            }
            ModuleDirective::UsesDirective(it) => ("USES", it.name(), Vec::new()),
            ModuleDirective::ProvidesDirective(it) => {
                let with = it
                    .with_clause()
                    .into_iter()
                    .flat_map(ferrocup_java_syntax::ast::WithClause::names);
                ("PROVIDES", it.name(), with.collect())
            }
        };
        self.tree(kind, directive.syntax().range(), |writer| {
            writer.name(name.expect("it has a name"));
            for other in others {
                writer.name(other);
            }
        });
    }
}
