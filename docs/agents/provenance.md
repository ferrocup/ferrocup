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
  still be run. The rule on unrelated projects below gives the one exception, for reading.
- **The source of a tool that Ferrocup competes with, or is checked against, is never read,**
  whatever its license. That covers google-java-format, Checkstyle, PMD, javac and the JDK. Such a
  tool is run, and what it does is learned from running it.
- **Source of an unrelated project may be read when its license allows it.** An unrelated project is
  one that is not related to lexing, parsing, formatting or linting. Its source may be read even
  when its license is not compatible with both, so long as that license allows it. Apache Commons
  Lang, under the Apache License 2.0, is such a project, and its files are read as part of the
  corpus. Nothing of an unrelated project is copied or ported into Ferrocup unless its license is
  compatible with both.
- **Reading or copying it is called out.** A comment where the knowledge or the code is used names
  the project and the file, and the description of the change says so too. A test case reduced from
  fetched test input is the exception: neither the test nor the description of the change names
  where it came from.
- **Copied code follows the requirements of the license it is taken under,** whether that is the MIT
  license or the Apache License 2.0. Its copyright and license notices are kept, and so is anything
  else that license requires.
- **The tests of a tool Ferrocup competes with are never fetched,** whether to run them, to compare
  with them or to read them. That avoids any possible license conflict or concern. The test inputs
  that Ferrocup commits are written for Ferrocup.
- **Content fetched from another project may be committed when its license allows it.** Two things
  must hold. The requirements of that license are followed: its notices are kept, and so is anything
  else it asks for. And those requirements still let Ferrocup be offered under the MIT license or
  the Apache License 2.0, at the user's choice. Content that doesn't meet both is fetched when it is
  needed and never committed. Code fetched as test input is the exception to this rule: the next
  rule covers it.
- **Code fetched as test input comes from an unrelated project, and is never committed.** Code of a
  project that is not related to lexing, parsing, formatting or linting may be fetched and used as
  test input, so long as that project's license allows it. Ferrocup is run on the fetched files,
  they may be read as the rule on unrelated projects allows, and none of them is committed. When a
  test needs to be added from one, it is first reduced to a minimal case that is not related to the
  source it came from, and the reduced case does not name that source.
- **A dependency must allow Ferrocup to be offered under both licenses.**

## What you may use

- **Documentation:** the user guides, rule descriptions and published style guides of upstream
  tools.
- **Specifications:** the Java Language Specification, the Java Virtual Machine Specification, JEPs,
  the JDK's specification of documentation comments and the CommonMark specification. Cite them by
  section number in a comment rather than quoting them at length, and never copy the specification's
  grammar text.
- **Observable behavior:** run an upstream tool and study what it produces. "What does javac report
  for this input?" is answered by running javac, and the answer becomes a test.
- **The declarations of a JDK's classes, as `javap` prints them:** the names and signatures of
  classes and their members. That includes classes a JDK does not export, so that a check can call
  them when it runs the JDK. Never `javap -c`, or any other output that shows the code of a method,
  and never the source.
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
