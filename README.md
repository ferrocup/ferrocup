# Ferrocup

Ferrocup is a formatter and linter for Java, written in Rust. It is one native binary, `ferr`, for
use from the command line and in an IDE.

> **Status: alpha.** The formatter works and can be tried today. Expect bugs, and expect its output
> and its settings to change between versions. The linter is not built yet.

| Tool      | What it does                                            | Status  |
| --------- | ------------------------------------------------------- | ------- |
| Formatter | Rewrites Java source in a consistent style              | Alpha   |
| Linter    | Reports likely mistakes and style problems in Java code | Planned |

[Getting started](docs/guide/getting-started.md) shows how to install Ferrocup and format a first
project, and [the user guide](docs/guide/README.md) covers the rest, the VS Code extension included.
[The roadmap](docs/roadmap.md) says what comes next.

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
