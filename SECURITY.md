# Security policy

## How to report a problem

Report a security problem privately, through
[GitHub's private vulnerability reporting](https://github.com/ferrocup/ferrocup/security/advisories/new).
Please don't open a public issue or pull request for it.

A report is most useful when it says:

- what can go wrong, and what someone would need to make it happen
- the version, from `ferr --version`, or the commit
- the operating system and the CPU
- the steps that show it, with a file or a project if one is needed
- whether anyone else knows of it

The maintainer aims to acknowledge a report within seven days.

## What this covers

- `ferr`
- the VS Code extension
- how Ferrocup is released, and the key that signs a release

If you think that this key is exposed, please report that too.

## Which versions get fixes

Only the newest release gets fixes. Ferrocup has no release yet, so until there is one a fix goes to
the newest commit on `main`.
