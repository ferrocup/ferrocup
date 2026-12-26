# Ferrocup

Ferrocup is a toolchain for Java, written in Rust. It is being built as one native binary, `ferr`,
that formats and lints Java code. Ferrocup is intended for use both from the command line and in an
IDE.

> **Status: early development.** Nothing can be installed yet, and `ferr` built from this repository
> has a few commands. `ferr licenses` prints the licenses of Ferrocup and of what it is built from.
> `ferr config` shows the settings for a path. `ferr fmt` formats the Java files of a project: it
> lays them out, and makes safe rewrites, such as putting the imports in order and removing unused
> ones. This page describes what is being built, not what exists today.
> [The roadmap](docs/roadmap.md) gives the order it is built in.

## What is being built

Ferrocup has four parts. The lexer and the parser read Java source, and the formatter and the linter
are the tools built on them.

| Part      | What it does                                            |
| --------- | ------------------------------------------------------- |
| Lexer     | Splits Java source text into tokens                     |
| Parser    | Turns the tokens into a syntax tree                     |
| Formatter | Rewrites Java source in a consistent style              |
| Linter    | Reports likely mistakes and style problems in Java code |

## Priorities

Ferrocup's priorities are strictly ordered. When two of them conflict, the earlier one wins.

1. **Correctness.** A tool that rewrites source code has to be trusted. Formatting must never change
   what a program means.
2. **User experience.** Output and errors that are clear enough to act on.
3. **Performance.** Fast enough to run on every save and across a large codebase.

## An independent implementation

Ferrocup is written for Ferrocup. It is not a port of an existing Java tool. It is built from the
Java specifications and from what existing tools can be seen to do when they are run, and not from
their source code. [docs/agents/provenance.md](docs/agents/provenance.md) has the full rules.

## Contributing

Ferrocup is not open to contributions at this time.

The rules that work in this repository follows are in [AGENTS.md](AGENTS.md). They apply to people
and to coding agents alike.

## License

Ferrocup is offered under either of these licenses, at your choice:

- the MIT license ([LICENSE-MIT](LICENSE-MIT))
- the Apache License 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
