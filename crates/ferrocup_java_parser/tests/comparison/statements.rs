//! Ferrocup's statements in the terms of javac's (JLS 14).

use ferrocup_java_syntax::ast::{
    CaseItem, CatchClause, CatchParameter, Expr, ExprList, FinallyClause, ForStmt, IfStmt,
    LocalVariableDecl, Pattern, Resource, Resources, Stmt, SwitchBlock, SwitchCase, SwitchLabel,
    SwitchRuleBody, TryStmt, TypedNode as _,
};
use ferrocup_java_syntax::{SyntaxElement, SyntaxKind};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::TextRange;

use crate::trees::Writer;

impl Writer<'_> {
    pub(crate) fn statement(&mut self, statement: Stmt<'_>) {
        let range = statement.syntax().range();
        match statement {
            Stmt::Block(block) => self.block(Some(block)),
            Stmt::LocalVariableStmt(variables) => {
                let declaration = variables.local_variable_decl();
                self.local_variables(declaration.expect("it declares something"), Some(range));
            }
            Stmt::TypeDecl(declaration) => self.declaration(declaration),
            Stmt::EmptyStmt(_) => self.tree("EMPTY_STATEMENT", range, |_| {}),
            Stmt::LabeledStmt(labeled) => {
                self.tree("LABELED_STATEMENT", range, |writer| {
                    writer.body(labeled.body());
                });
            }
            Stmt::ExprStmt(expression) => {
                let expression = expression.expr().expect("it has an expression");
                self.tree("EXPRESSION_STATEMENT", range, |writer| {
                    writer.expression(expression);
                });
            }
            Stmt::IfStmt(chain) => self.if_statement(chain),
            Stmt::AssertStmt(assert) => self.tree("ASSERT", range, |writer| {
                writer.expression(assert.condition().expect("it has a condition"));
                writer.optional(assert.detail());
            }),
            Stmt::SwitchStmt(switch) => self.tree("SWITCH", range, |writer| {
                writer.condition(switch.selector());
                writer.switch_block(switch.switch_block(), false);
            }),
            Stmt::WhileStmt(loop_) => self.tree("WHILE_LOOP", range, |writer| {
                writer.condition(loop_.condition());
                writer.body(loop_.body());
            }),
            Stmt::DoStmt(loop_) => self.tree("DO_WHILE_LOOP", range, |writer| {
                writer.body(loop_.body());
                writer.condition(loop_.condition());
            }),
            Stmt::ForStmt(loop_) => self.for_statement(loop_),
            Stmt::ForEachStmt(loop_) => self.tree("ENHANCED_FOR_LOOP", range, |writer| {
                writer.local_variables(loop_.variable().expect("it has a variable"), None);
                writer.expression(loop_.iterated().expect("it has a collection"));
                writer.body(loop_.body());
            }),
            Stmt::BreakStmt(_) => self.tree("BREAK", range, |_| {}),
            Stmt::ContinueStmt(_) => self.tree("CONTINUE", range, |_| {}),
            Stmt::YieldStmt(yielded) => self.tree("YIELD", range, |writer| {
                writer.expression(yielded.expr().expect("it has a value"));
            }),
            Stmt::ReturnStmt(returned) => self.tree("RETURN", range, |writer| {
                writer.optional(returned.expr());
            }),
            Stmt::ThrowStmt(thrown) => self.tree("THROW", range, |writer| {
                writer.expression(thrown.expr().expect("it has a value"));
            }),
            Stmt::SynchronizedStmt(synchronized) => self.tree("SYNCHRONIZED", range, |writer| {
                writer.condition(synchronized.lock());
                writer.block(synchronized.block());
            }),
            Stmt::TryStmt(try_) => self.try_statement(try_),
        }
    }

    fn body(&mut self, body: Option<Stmt<'_>>) {
        self.statement(body.expect("it has a statement"));
    }

    pub(crate) fn optional(&mut self, expression: Option<Expr<'_>>) {
        if let Some(expression) = expression {
            self.expression(expression);
        }
    }

    /// `(a)` after a keyword, which javac gives as an expression in parentheses.
    pub(crate) fn condition(&mut self, condition: Option<Expr<'_>>) {
        let condition = condition.expect("it has an expression");
        let around = condition.syntax().parent().expect("it is in a statement");
        let parentheses = |kind| {
            let mut tokens = around.children_with_tokens();
            tokens
                .find(|child| child.kind() == kind)
                .map(SyntaxElement::range)
        };
        let start = parentheses(SyntaxKind::LParen)
            .expect("it has a `(`")
            .start();
        let end = parentheses(SyntaxKind::RParen).expect("it has a `)`").end();
        let range = TextRange::new(start, end).expect("they have an order");
        self.tree("PARENTHESIZED", range, |writer| {
            writer.expression(condition);
        });
    }

    /// A variable for each name, from the start of the declaration to the `,` or the `;` after it. The
    /// last one ends where its declaration does.
    fn local_variables(&mut self, declaration: LocalVariableDecl<'_>, around: Option<TextRange>) {
        let written = declaration.syntax().range();
        let commas = declaration.syntax().children_with_tokens();
        let mut ends: Vec<_> = commas
            .filter(|child| child.kind() == SyntaxKind::Comma)
            .map(|child| child.range().end())
            .collect();
        ends.push(around.unwrap_or(written).end());
        for (variable, end) in declaration.variable_declarators().zip(ends) {
            let range = TextRange::new(written.start(), end).expect("it has an order");
            self.tree("VARIABLE", range, |writer| {
                writer.modifiers(declaration.modifiers(), None);
                let declared = declaration.declared_type().expect("it has a type");
                writer.type_of_variable(declared, variable.dimensions().collect());
                if let Some(initializer) = variable.initializer() {
                    writer.initializer(initializer);
                }
            });
        }
    }

    /// An `if` for each clause, inside the one before it.
    fn if_statement(&mut self, chain: IfStmt<'_>) {
        let depth = self.depth;
        let end = chain.syntax().range().end();
        for clause in chain.if_clauses() {
            let range = TextRange::new(clause.syntax().range().start(), end);
            self.tree("IF", range.expect("it has an order"), |_| {});
            self.depth += 1;
            self.condition(clause.condition());
            self.body(clause.body());
        }
        if let Some(last) = chain.else_branch() {
            self.statement(last);
        }
        self.depth = depth;
    }

    pub(crate) fn switch_block(&mut self, block: Option<SwitchBlock<'_>>, has_value: bool) {
        for case in block.expect("it has a block").cases() {
            self.tree("CASE", case.syntax().range(), |writer| match case {
                SwitchCase::SwitchGroup(group) => {
                    writer.switch_label(group.switch_label());
                    for statement in group.stmts() {
                        writer.statement(statement);
                    }
                }
                SwitchCase::SwitchRule(rule) => {
                    writer.switch_label(rule.switch_label());
                    match rule.body().expect("it has a body") {
                        SwitchRuleBody::Block(block) => writer.block(Some(block)),
                        SwitchRuleBody::ThrowStmt(thrown) => {
                            writer.statement(Stmt::ThrowStmt(thrown));
                        }
                        // It is the value, without its `;`.
                        SwitchRuleBody::ExprStmt(value) if has_value => {
                            writer.expression(value.expr().expect("it has a value"));
                        }
                        SwitchRuleBody::ExprStmt(expression) => {
                            writer.statement(Stmt::ExprStmt(expression));
                        }
                    }
                }
            });
        }
    }

    /// The constants of a label. From JDK 19 on each is in a tree of its own, and `default` is one.
    fn switch_label(&mut self, label: Option<SwitchLabel<'_>>) {
        let label = label.expect("it has a label");
        let has_labels = self.version >= JavaVersion::JAVA_19;
        for item in label.items() {
            let range = item.syntax().range();
            match item {
                CaseItem::Expr(constant) if has_labels => {
                    self.tree("CONSTANT_CASE_LABEL", range, |writer| {
                        writer.expression(constant);
                    });
                }
                CaseItem::Expr(constant) => self.expression(constant),
                CaseItem::Pattern(pattern) => {
                    self.tree("PATTERN_CASE_LABEL", range, |writer| {
                        writer.pattern(pattern);
                    });
                }
                CaseItem::CaseDefault(_) => self.tree("DEFAULT_CASE_LABEL", range, |_| {}),
            }
        }
        let default = label.syntax().first_token();
        if default.kind() == SyntaxKind::DefaultKw && has_labels {
            self.tree("DEFAULT_CASE_LABEL", default.range(), |_| {});
        }
        if let Some(guard) = label.guard() {
            self.expression(guard.condition().expect("it has a condition"));
        }
    }

    pub(crate) fn pattern(&mut self, pattern: Pattern<'_>) {
        let range = pattern.syntax().range();
        match pattern {
            Pattern::TypePattern(typed) => self.tree("BINDING_PATTERN", range, |writer| {
                writer.tree("VARIABLE", range, |writer| {
                    writer.modifiers(typed.modifiers(), None);
                    let declared = typed.declared_type().expect("it has a type");
                    writer.type_of_variable(declared, Vec::new());
                });
            }),
            Pattern::RecordPattern(record) => {
                self.tree("DECONSTRUCTION_PATTERN", range, |writer| {
                    writer.type_(record.record_type().expect("it has a type"));
                    let components = record.component_patterns().expect("it has components");
                    for component in components.patterns() {
                        writer.pattern(component);
                    }
                });
            }
            // It starts where the token after it does.
            Pattern::UnnamedPattern(unnamed) => {
                let word = unnamed.syntax().last_token();
                let mut after = std::iter::successors(word.next(), |token| token.next());
                let next = after.find(|token| !token.kind().is_skipped());
                let start = self.range(next.expect("a token comes after it").range()).0;
                let end = self.range(word.range()).1;
                self.tree_at("ANY_PATTERN", Some(start), Some(end), |_| {});
            }
        }
    }

    fn for_statement(&mut self, loop_: ForStmt<'_>) {
        self.tree("FOR_LOOP", loop_.syntax().range(), |writer| {
            if let Some(declaration) = loop_.local_variable_decl() {
                writer.local_variables(declaration, None);
            }
            writer.statement_expressions(loop_.initializers());
            writer.optional(loop_.condition());
            writer.statement_expressions(loop_.updates());
            writer.body(loop_.body());
        });
    }

    /// The expressions in a `for` that stand for statements.
    fn statement_expressions(&mut self, list: Option<ExprList<'_>>) {
        for expression in list.into_iter().flat_map(ExprList::exprs) {
            self.tree(
                "EXPRESSION_STATEMENT",
                expression.syntax().range(),
                |writer| {
                    writer.expression(expression);
                },
            );
        }
    }

    fn try_statement(&mut self, try_: TryStmt<'_>) {
        self.tree("TRY", try_.syntax().range(), |writer| {
            if let Some(resources) = try_.resources() {
                writer.resources(resources);
            }
            writer.block(try_.block());
            for clause in try_.catch_clauses() {
                writer.catch_clause(clause);
            }
            writer.block(try_.finally_clause().and_then(FinallyClause::block));
        });
    }

    /// The resources of a `try`, each of which ends after the `;` that is after it.
    fn resources(&mut self, resources: Resources<'_>) {
        let semicolons = resources.syntax().children_with_tokens();
        let mut semicolons = semicolons
            .filter(|child| child.kind() == SyntaxKind::Semi)
            .map(SyntaxElement::range);
        for resource in resources.resources() {
            let end = semicolons.next();
            match resource {
                Resource::LocalVariableDecl(declaration) => {
                    let first = self.records.len();
                    self.local_variables(declaration, end);
                    // JDK 9 to 19 give one without modifiers the place of its type for them.
                    if declaration.modifiers().is_none() && matches!(self.version.number(), 9..=19)
                    {
                        let declared = declaration.declared_type().expect("it has a type");
                        let (start, end) = self.range(declared.syntax().range());
                        let modifiers = &mut self.records[first + 1];
                        (modifiers.start, modifiers.end) = (Some(start), Some(end));
                    }
                }
                Resource::Expr(expression) => {
                    let first = self.records.len();
                    self.expression(expression);
                    if let Some(end) = end {
                        self.records[first].end = Some(self.range(end).1);
                    }
                }
            }
        }
    }

    fn catch_clause(&mut self, clause: CatchClause<'_>) {
        self.tree("CATCH", clause.syntax().range(), |writer| {
            writer.catch_parameter(clause.catch_parameter().expect("it has a parameter"));
            writer.block(clause.block());
        });
    }

    fn catch_parameter(&mut self, parameter: CatchParameter<'_>) {
        self.tree("VARIABLE", parameter.syntax().range(), |writer| {
            writer.modifiers(parameter.modifiers(), None);
            let types: Vec<_> = parameter.types().collect();
            let dimensions = parameter.dimensions().collect();
            let [first, .., last] = types.as_slice() else {
                writer.type_with(types[0], None, dimensions);
                return;
            };
            let (first, last) = (first.syntax().range(), last.syntax().range());
            let union = TextRange::new(first.start(), last.end()).expect("they have an order");
            writer.brackets(union, dimensions, |writer| {
                writer.tree("UNION_TYPE", union, |writer| {
                    for type_ in types {
                        writer.type_(type_);
                    }
                });
            });
        });
    }
}
