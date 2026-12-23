# Provenance: what may be read, used and copied

Ferrocup does the work of google-java-format, Checkstyle and PMD. It must be an independent
implementation. These rules apply to people and to agents alike, and to every part of the
repository, tests included.

Ferrocup is offered under the MIT license ([LICENSE-MIT](../../LICENSE-MIT)) or the Apache License
2.0 ([LICENSE-APACHE](../../LICENSE-APACHE)), at the user's choice. The rules below follow from
that.

## The rules

- **All of Ferrocup's code is written to be compatible with both the MIT license and the Apache
  License 2.0.**
- **Source code is read or copied only if its license is compatible with both the MIT license and
  the Apache License 2.0,** because Ferrocup is offered under both. That holds for tests too, and
  for every part of Ferrocup. Source under the Apache License 2.0 alone does not qualify, because it
  could not be offered under the MIT license. This is about reading and copying source: a tool may
  still be run.
- **Reading or copying it is called out.** A comment where the knowledge or the code is used names
  the project and the file, and the description of the change says so too.
- **Copied code follows the requirements of the license it is taken under,** whether that is the MIT
  license or the Apache License 2.0. Its copyright and license notices are kept, and so is anything
  else that license requires.
- **The tests of a tool Ferrocup competes with are never fetched,** whether to run them, to compare
  with them or to read them. That avoids any possible license conflict or concern. Ferrocup's test
  inputs are written for Ferrocup.
- **Anything else fetched from another project is never committed.**
- **A dependency must allow Ferrocup to be offered under both licenses.**

## What you may use

- **Documentation:** the user guides, rule descriptions and published style guides of upstream
  tools.
- **Specifications:** the Java Language Specification, the Java Virtual Machine Specification and
  JEPs. Cite them by section number in a comment rather than quoting them at length, and never copy
  the specification's grammar text.
- **Observable behavior:** run an upstream tool and study what it produces. "What does javac report
  for this input?" is answered by running javac, and the answer becomes a test.
- **Names and concepts:** rule names, option names and general ideas. What Ferrocup says about them
  is written in your own words, and may link to the upstream documentation it relates to.
- **Output of upstream tools on Ferrocup's own inputs.** Expected output made by running an upstream
  tool on a test input written for Ferrocup may be committed.

## What you may not do

- **Copy** code, comments, test files or documentation text from another project whose license is
  not compatible with both the MIT license and the Apache License 2.0.
- **Port** it: translate it from Java or any other language to Rust, or reproduce its structure,
  control flow or data layout, even if every line is rewritten, unless the original's license is
  compatible with both.
- **Work from source you may not read:** have it open, or consult it, while writing the same part of
  Ferrocup.
- **Ask an AI tool to do any of the above.** Don't prompt a tool to port, translate or reproduce
  upstream code, and review generated code with that risk in mind.

If a question can only be answered by reading source you may not read, answer it by running the tool
on test inputs. If that can't answer it either, stop and ask.

## Reporting a concern

If you believe something in Ferrocup was copied or ported against these rules, say so to the
maintainer before doing anything else. Code with unclear provenance is removed or rewritten.
