//! Whether a release may start: the Ready stage.
//!
//! Every run needs a version that is three numbers and is the root `Cargo.toml`'s. A release needs
//! more, which a dry run only lists. What only GitHub knows is read from a folder of its answers. Each
//! file there holds a list, with an entry for each page of the answer, as `gh api --paginate --slurp`
//! writes it:
//!
//! | File | What was asked for |
//! | --- | --- |
//! | `main.json` | `git/ref/heads/main` |
//! | `tags.json` | `git/matching-refs/tags/v<version>` |
//! | `runs.json` | `actions/runs?head_sha=<commit>` |
//! | `releases.json` | The runs of the release workflow |
//! | `jobs/<run>.json` | `actions/runs/<run>/jobs?filter=all`, for this run and each release of the version |
//! | `environments/<name>.json` | `environments/<name>` |
//! | `branches/<name>.json` | `environments/<name>/deployment-branch-policies` |
//!
//! An answer that is missing, or that is not what GitHub gives, is a problem and never a yes.

use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::files::TARGETS;
use crate::{Failure, Kind, changelog, version};

/// The environments that the maintainer guards: the one with the key, the one for publishing and the one
/// for the two registries, which holds no secret.
const ENVIRONMENTS: [&str; 3] = ["release-sign", "release-publish", "release-registries"];
/// The account of the maintainer.
const MAINTAINER: &str = "nrayburn-tech";
/// The name of the job that signs with the real key.
const SIGN_JOB: &str = "Sign";
/// The workflow that makes a release.
const RELEASE: &str = "release.yml";
/// The stages of a release, as the design document has them. A job of the workflow has the name of its
/// stage, and more may follow in brackets. The parts of Check and of Extension are asked for one by one,
/// because each does something else.
const STAGES: [&str; 12] = [
    "Ready",
    "Build",
    "Run",
    "Check (runs)",
    "Check (builds)",
    "Check (traced runs)",
    "Pack",
    SIGN_JOB,
    "Verify",
    "Publish",
    "Extension (VS Code Marketplace)",
    "Extension (Open VSX Registry)",
];
/// The folder of the workflows.
const WORKFLOWS: &str = ".github/workflows";
/// The workflows that a release does not wait for. It waits for every other one, so a new check is
/// waited for until a person says otherwise here.
const NOT_WAITED_FOR: [&str; 5] = [
    // It is the one that asks.
    RELEASE,
    // A release runs the same recipe itself.
    "advisories.yml",
    // It checks the title of a pull request, and runs for nothing else.
    "title.yml",
    // It measures and never fails, and a person starts it when a number is asked for.
    "bench.yml",
    // It tries other random input each time, so what it finds can be much older than the commit.
    FUZZ,
];
/// The workflow that runs the fuzz targets.
const FUZZ: &str = "fuzz.yml";
/// The extension's list of the public keys.
pub(crate) const KEYS: &str = "editors/vscode/src/keys.ts";

/// How the text of every public key on P-384 starts: its form and its curve, in X.509 and Base64.
const P384: &str = "MHYwEAYHKoZIzj0CAQYFK4EEACIDYgAE";
/// The length of that text.
const P384_LENGTH: usize = 160;

/// The run that asks.
#[derive(Debug)]
pub(crate) struct Run {
    /// The commit it was started on.
    pub(crate) commit: String,
    /// The branch, such as `refs/heads/main`.
    pub(crate) reference: String,
    /// The number of the run.
    pub(crate) id: u64,
    /// How often it was started, counted from 1.
    pub(crate) attempt: u64,
}

/// Whether a run of this kind may go on. It gives the lines to print.
pub(crate) fn ready(
    kind: Kind,
    version: &str,
    root: &Path,
    answers: &Path,
    run: &Run,
) -> Result<Vec<String>, Failure> {
    if !version::is_version(version) {
        return Err(format!(
            "the version is three numbers without a leading zero, such as 1.2.0, and not {version:?}"
        )
        .into());
    }
    let cargo_toml = read(root, "Cargo.toml")?;
    let held = version::of_workspace(&cargo_toml)
        .ok_or_else(|| "Cargo.toml has no `version` under `[workspace.package]`".to_owned())?;
    if held != version {
        return Err(format!("the version of Cargo.toml is {held}, and not {version}").into());
    }
    let problems = for_a_release(kind, version, root, &Answers(answers), run);
    match kind {
        Kind::Release if problems.is_empty() => Ok(vec![format!("{version} may be released")]),
        Kind::Release => Err(Failure::Refused(problems)),
        Kind::DryRun => {
            let mut lines: Vec<String> = problems
                .iter()
                .map(|problem| format!("a release would still need: {problem}"))
                .collect();
            lines.push(format!("a dry run of {version} may start"));
            Ok(lines)
        }
    }
}

/// Everything that keeps a release from starting.
fn for_a_release(
    kind: Kind,
    version: &str,
    root: &Path,
    answers: &Answers,
    run: &Run,
) -> Vec<String> {
    let mut problems = Vec::new();
    // Every check runs, so that one run shows all there is to do.
    for found in [
        on_main(answers, run),
        every_stage(root),
        checks_passed(root, answers, &run.commit),
        extension_version(root, version),
        read(root, "CHANGELOG.md")
            .map(|log| changelog::problem(&log, version).into_iter().collect()),
        no_tag(answers, version),
        never_signed(kind, answers, version, run),
        read(root, KEYS).map(|keys| two_keys(&keys).into_iter().collect()),
        musl_notice(root),
        linked_notices(root),
    ] {
        problems.extend(found.unwrap_or_else(|problem| vec![problem]));
    }
    for name in ENVIRONMENTS {
        match environment(answers, name) {
            Ok(found) => problems.extend(found),
            Err(problem) => problems.push(problem),
        }
    }
    problems
}

fn read(root: &Path, path: &str) -> Result<String, String> {
    fs::read_to_string(root.join(path)).map_err(|error| format!("cannot read {path}: {error}"))
}

/// The folder of GitHub's answers.
struct Answers<'a>(&'a Path);

impl Answers<'_> {
    /// The pages of one answer.
    fn pages(&self, name: &str) -> Result<Vec<Value>, String> {
        let unusable = |why: &dyn std::fmt::Display| format!("GitHub's answer {name}.json: {why}");
        let text = fs::read(self.0.join(format!("{name}.json"))).map_err(|e| unusable(&e))?;
        match serde_json::from_slice(&text).map_err(|error| unusable(&error))? {
            Value::Array(pages) if !pages.is_empty() => Ok(pages),
            _ => Err(unusable(&"it is not a list of pages")),
        }
    }

    /// The one page of an answer that has no list.
    fn one(&self, name: &str) -> Result<Value, String> {
        let mut pages = self.pages(name)?;
        match (pages.pop(), pages.is_empty()) {
            (Some(page), true) => Ok(page),
            _ => Err(format!(
                "GitHub's answer {name}.json has more than one page"
            )),
        }
    }

    /// What every page of an answer has under `key`, together. GitHub says how many there are, and
    /// none may be missing.
    fn all(&self, name: &str, key: &str) -> Result<Vec<Value>, String> {
        let unusable = || format!("GitHub's answer {name}.json is not a whole list of `{key}`");
        let mut all = Vec::new();
        let mut count = None;
        for page in self.pages(name)? {
            count = page.get("total_count").and_then(Value::as_u64);
            all.extend(
                page.get(key)
                    .and_then(Value::as_array)
                    .ok_or_else(unusable)?
                    .iter()
                    .cloned(),
            );
        }
        if count != u64::try_from(all.len()).ok() {
            return Err(unusable());
        }
        Ok(all)
    }
}

/// The text of a member, or nothing when it is not there or is not text.
fn text<'a>(value: &'a Value, pointer: &str) -> &'a str {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn on_main(answers: &Answers, run: &Run) -> Result<Vec<String>, String> {
    let mut problems = Vec::new();
    if run.reference != "refs/heads/main" {
        problems.push(format!("the run is on {}, and not on main", run.reference));
    }
    let main = answers.one("main")?;
    let newest = text(&main, "/object/sha");
    if newest.is_empty() || newest != run.commit {
        problems.push(format!(
            "the commit {} is not the newest one of main",
            run.commit
        ));
    }
    Ok(problems)
}

/// Asks that the workflow has a job for every stage, so that no release skips one.
fn every_stage(root: &Path) -> Result<Vec<String>, String> {
    let workflow = read(root, &format!("{WORKFLOWS}/{RELEASE}"))?;
    // The name of a job is four spaces in, and the one of a step is further.
    let names: Vec<&str> = workflow
        .lines()
        .filter_map(|line| line.strip_prefix("    name: "))
        .collect();
    let is_there = |stage: &str| {
        names.iter().any(|name| {
            let more = name.strip_prefix(stage);
            // Earlier runs are searched for the exact name of the job that signs.
            more.is_some_and(|more| more.is_empty() || stage != SIGN_JOB && more.starts_with(" ("))
        })
    };
    Ok(STAGES
        .into_iter()
        .filter(|stage| !is_there(stage))
        .map(|stage| format!("{RELEASE} has no job for the stage {stage}"))
        .collect())
}

/// Asks that the newest run of every workflow that is waited for passed on the commit, on `main`. A run
/// for a pull request does not count: it checks what a merge would give.
fn checks_passed(root: &Path, answers: &Answers, commit: &str) -> Result<Vec<String>, String> {
    let runs = answers.all("runs", "workflow_runs")?;
    let mut problems = Vec::new();
    for workflow in workflows(root)? {
        let newest = runs
            .iter()
            .filter(|run| {
                let path = text(run, "/path");
                // GitHub may add the branch to the path, after an `@`.
                path.split('@').next() == Some(&format!("{WORKFLOWS}/{workflow}"))
                    && text(run, "/head_sha") == commit
                    && text(run, "/head_branch") == "main"
                    && ["push", "schedule", "workflow_dispatch"].contains(&text(run, "/event"))
            })
            .max_by_key(|run| run.get("run_number").and_then(Value::as_u64));
        match newest {
            None => problems.push(format!("{workflow} has not run on the commit, on main")),
            Some(run) if text(run, "/conclusion") != "success" => {
                problems.push(format!(
                    "the newest run of {workflow} on the commit has not passed"
                ));
            }
            Some(_) => {}
        }
    }
    Ok(problems)
}

/// The names of the workflows that a release waits for.
fn workflows(root: &Path) -> Result<Vec<String>, String> {
    let failed = |error| format!("cannot read {WORKFLOWS}: {error}");
    let mut names = Vec::new();
    for entry in fs::read_dir(root.join(WORKFLOWS)).map_err(failed)? {
        let name = entry
            .map_err(failed)?
            .file_name()
            .to_string_lossy()
            .into_owned();
        let is_workflow = Path::new(&name)
            .extension()
            .is_some_and(|extension| extension == "yml" || extension == "yaml");
        if is_workflow && !NOT_WAITED_FOR.contains(&name.as_str()) {
            names.push(name);
        }
    }
    if names.is_empty() {
        return Err(format!("{WORKFLOWS} holds no check"));
    }
    names.sort();
    Ok(names)
}

fn extension_version(root: &Path, version: &str) -> Result<Vec<String>, String> {
    let path = "editors/vscode/package.json";
    let manifest: Value =
        serde_json::from_str(&read(root, path)?).map_err(|error| format!("{path}: {error}"))?;
    let held = text(&manifest, "/version");
    Ok(if held == version {
        Vec::new()
    } else {
        vec![format!(
            "the version of {path} is {held:?}, and not {version}"
        )]
    })
}

fn no_tag(answers: &Answers, version: &str) -> Result<Vec<String>, String> {
    let tag = format!("refs/tags/v{version}");
    for page in answers.pages("tags")? {
        // GitHub gives every tag that starts with the name, such as `v1.2.01`.
        let tags = page
            .as_array()
            .ok_or("GitHub's answer tags.json is not a list of tags")?;
        for found in tags {
            match text(found, "/ref") {
                "" => return Err("GitHub's answer tags.json has a tag with no name".to_owned()),
                name if name == tag => {
                    return Ok(vec![format!("the tag v{version} is there already")]);
                }
                _ => {}
            }
        }
    }
    Ok(Vec::new())
}

/// What GitHub shows as the name of a run that is a release of `version`.
fn title(version: &str) -> String {
    format!("Release {version}")
}

/// Asks that no other release run of the version is under way, and that none reached the job that signs.
/// Whether it signed can't be told for sure, so a job that was refused or stopped counts too.
fn never_signed(
    kind: Kind,
    answers: &Answers,
    version: &str,
    this: &Run,
) -> Result<Vec<String>, String> {
    let mut problems = Vec::new();
    let mut own_title = None;
    for run in answers.all("releases", "workflow_runs")? {
        let id = run
            .get("id")
            .and_then(Value::as_u64)
            .ok_or("GitHub's answer releases.json has a run with no number")?;
        let shown = text(&run, "/display_title");
        if shown.is_empty() {
            return Err(format!(
                "GitHub's answer releases.json has no name for run {id}"
            ));
        }
        if id == this.id {
            own_title = Some(shown.to_owned());
        } else if shown != title(version) {
            continue;
        } else if text(&run, "/status") != "completed" {
            // GitHub lists a job only once the ones that it waits for are done, so nothing would show
            // that this run is on its way to sign.
            problems.push(format!("run {id}, for {version} too, is not over"));
            continue;
        }
        let reached = answers
            .all(&format!("jobs/{id}"), "jobs")?
            .iter()
            .any(|job| {
                // The job of this very start of this run is still to come.
                let attempt = job.get("run_attempt").and_then(Value::as_u64);
                let to_come =
                    id == this.id && attempt.is_some_and(|attempt| attempt >= this.attempt);
                text(job, "/name") == SIGN_JOB && text(job, "/conclusion") != "skipped" && !to_come
            });
        if reached {
            problems.push(format!(
                "run {id} reached the signing of {version}, so the next release takes a new number"
            ));
        }
    }
    match own_title {
        // It is then the list of another workflow, or an old one.
        None => problems.push("GitHub's answer releases.json does not list this run".to_owned()),
        // Earlier runs are found by their names, so the name of this one shows that the form is right.
        Some(shown) if kind == Kind::Release && shown != title(version) => problems.push(format!(
            "this run is called {shown:?}, and not {:?}, by which a later run would find it",
            title(version)
        )),
        Some(_) => {}
    }
    Ok(problems)
}

/// Asks that the notices of each musl build have musl's own `COPYRIGHT` file, which names the authors of
/// every part of it. `docs/design/license-notices.md` asks for it before such a build is published.
fn musl_notice(root: &Path) -> Result<Vec<String>, String> {
    let mut problems = Vec::new();
    for target in TARGETS.iter().filter(|target| target.ends_with("-musl")) {
        let path = format!("crates/ferrocup_cli/notices/{target}.txt");
        let list = read(root, &path)?;
        let has_text = list
            .lines()
            .skip_while(|line| {
                let version = line.strip_prefix("musl ");
                !version.is_some_and(version::is_version)
            })
            // Its name and its license. The next one is of the next part.
            .skip(2)
            .take_while(|line| !line.starts_with("license: "))
            .any(|line| line == "--- COPYRIGHT");
        if !has_text {
            problems.push(format!("{path} has no `COPYRIGHT` file of musl's own"));
        }
    }
    Ok(problems)
}

/// Asks that the notices of each glibc build name the start files of GCC, and those of each Windows build
/// the C runtime. The linkers take both from outside the Rust toolchain, and a person writes the items.
fn linked_notices(root: &Path) -> Result<Vec<String>, String> {
    let mut problems = Vec::new();
    for target in TARGETS {
        let (is_it, what): (fn(&str) -> bool, _) = if target.ends_with("-linux-gnu") {
            (
                |name| name.starts_with("Start files of GCC "),
                "GCC's start files",
            )
        } else if target.ends_with("-windows-msvc") {
            (|name| name.contains("C runtime"), "the C runtime")
        } else {
            continue;
        };
        let path = format!("crates/ferrocup_cli/notices/{target}.txt");
        let list = read(root, &path)?;
        // The line after the name of an item is the one with its license.
        let mut items = list
            .lines()
            .zip(list.lines().skip(1))
            .filter(|(_, next)| next.starts_with("license: "));
        if !items.any(|(name, _)| is_it(name)) {
            problems.push(format!("{path} has no item for {what}"));
        }
    }
    Ok(problems)
}

/// What every public key in a text starts with.
const KEY_START: &str = "-----BEGIN PUBLIC KEY-----";
const KEY_END: &str = "-----END PUBLIC KEY-----";

/// Asks for two different public keys in the extension's list of them, and for nothing else in it that
/// looks like a key.
fn two_keys(keys: &str) -> Option<String> {
    if keys.contains("PRIVATE KEY") {
        return Some(format!("{KEYS} holds a private key"));
    }
    let found = keys.split(KEY_START).skip(1).map(key).collect::<Vec<_>>();
    not_two(KEYS, &found)
}

/// The Base64 text of each whole public key in `text`. The extension's code has the first line of a key
/// by itself too, which is none.
pub(crate) fn whole_keys(text: &str) -> Vec<String> {
    text.split(KEY_START)
        .skip(1)
        .filter(|block| block.contains(KEY_END))
        .map(key)
        .collect()
}

/// The Base64 text of the key that a block starts with. It may be written over several lines, or with
/// `\n` in a string.
fn key(block: &str) -> String {
    let body = block.split(KEY_END).next().unwrap_or_default();
    body.replace("\\n", "")
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// Why the keys found in `path` are not two different public keys on P-384.
pub(crate) fn not_two(path: &str, keys: &[String]) -> Option<String> {
    if keys
        .iter()
        .any(|key| !key.starts_with(P384) || key.len() != P384_LENGTH)
    {
        return Some(format!(
            "{path} holds something that is not a public key on P-384"
        ));
    }
    match keys {
        [one, other] if one != other => None,
        _ => Some(format!("{path} does not hold two different public keys")),
    }
}

/// Asks that an environment is there, waits for the maintainer alone, lets nobody pass that by, and takes only
/// `main`. GitHub makes an environment with no rules when a job names one that is not there.
fn environment(answers: &Answers, name: &str) -> Result<Vec<String>, String> {
    let found = answers.one(&format!("environments/{name}"))?;
    if text(&found, "/name") != name {
        return Err(format!("the environment {name} is not there"));
    }
    let mut problems = Vec::new();
    let rules = found.get("protection_rules").and_then(Value::as_array);
    let required = rules
        .into_iter()
        .flatten()
        .filter(|rule| text(rule, "/type") == "required_reviewers");
    let mut reviewers = Vec::new();
    for rule in required {
        // The maintainer starts the release too, so nobody could approve it.
        if rule.get("prevent_self_review") == Some(&Value::Bool(true)) {
            problems.push(format!(
                "the environment {name} does not let the person who starts a run approve it"
            ));
        }
        let of_rule = rule.get("reviewers").and_then(Value::as_array);
        reviewers.extend(
            of_rule
                .into_iter()
                .flatten()
                .map(|reviewer| (text(reviewer, "/type"), text(reviewer, "/reviewer/login"))),
        );
    }
    if reviewers != [("User", MAINTAINER)] {
        problems.push(format!(
            "the environment {name} does not wait for the approval of {MAINTAINER} alone"
        ));
    }
    if found.get("can_admins_bypass") != Some(&Value::Bool(false)) {
        problems.push(format!(
            "the environment {name} lets an administrator pass the approval by"
        ));
    }
    let custom = found.pointer("/deployment_branch_policy/custom_branch_policies");
    let branches = answers.all(&format!("branches/{name}"), "branch_policies")?;
    let only_main = matches!(branches.as_slice(), [branch]
        if text(branch, "/name") == "main" && text(branch, "/type") == "branch");
    if custom != Some(&Value::Bool(true)) || !only_main {
        problems.push(format!(
            "the environment {name} does not take only the branch main"
        ));
    }
    Ok(problems)
}

#[cfg(test)]
pub(crate) mod tests {
    use expect_test::expect;

    use serde_json::json;

    use super::*;
    use crate::testing::Folder;

    const VERSION: &str = "1.2.0";
    const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
    /// The item of musl, and that of GCC's files as the list of the ARM64 glibc build has it.
    const MUSL: &str = "musl 1.2.5\nlicense: MIT\n\n\n--- COPYRIGHT\nmusl\n";
    const GCC: &str = "Start files of GCC 8.5.0, crtbeginS and crtendS\nlicense: GPL-3.0-or-later WITH GCC-exception-3.1, which asks for no notice\n";
    /// Made up: no list has it yet.
    const C_RUNTIME: &str = "The C runtime 1.0\nlicense: another\n";

    /// A repository and GitHub's answers, all of them as a release needs them.
    struct Made {
        root: Folder,
        answers: Folder,
        run: Run,
    }

    pub(crate) fn a_key(letter: char) -> String {
        let body = format!(
            "{P384}{}",
            letter.to_string().repeat(P384_LENGTH - P384.len())
        );
        let (first, rest) = body.split_at(64);
        format!("-----BEGIN PUBLIC KEY-----\n{first}\n{rest}\n-----END PUBLIC KEY-----\n")
    }

    fn check_run(workflow: &str, number: u64, conclusion: Option<&str>) -> Value {
        json!({
            "id": number,
            "run_number": number,
            "path": format!("{WORKFLOWS}/{workflow}"),
            "head_sha": COMMIT,
            "head_branch": "main",
            "event": "push",
            "status": "completed",
            "conclusion": conclusion,
            "display_title": "a commit",
        })
    }

    fn release_run(id: u64, title: &str) -> Value {
        json!({"id": id, "display_title": title, "status": "completed"})
    }

    fn job(name: &str, attempt: u64, conclusion: Option<&str>) -> Value {
        json!({"name": name, "run_attempt": attempt, "conclusion": conclusion})
    }

    impl Made {
        fn new() -> Self {
            let made = Self {
                root: Folder::new(),
                answers: Folder::new(),
                run: Run {
                    commit: COMMIT.to_owned(),
                    reference: "refs/heads/main".to_owned(),
                    id: 9,
                    attempt: 1,
                },
            };
            let root = &made.root;
            root.file("Cargo.toml", "[workspace.package]\nversion = \"1.2.0\"\n");
            root.file("editors/vscode/package.json", r#"{"version": "1.2.0"}"#);
            root.file(
                "editors/vscode/src/keys.ts",
                format!("const KEYS = [`{}`, `{}`];", a_key('A'), a_key('B')),
            );
            root.file(
                "CHANGELOG.md",
                "## 1.2.0\nhttps://github.com/ferrocup/ferrocup/tree/v1.2.0/docs/guide\n",
            );
            for workflow in ["ci.yml", "javac.yml", "title.yml", "notes.txt"] {
                root.file(&format!("{WORKFLOWS}/{workflow}"), "");
            }
            for target in TARGETS {
                let item = match target.rsplit('-').next() {
                    Some("musl") => MUSL,
                    Some("gnu") => GCC,
                    Some("msvc") => C_RUNTIME,
                    _ => "",
                };
                made.notices(target, item);
            }
            made.stages(&STAGES);
            made.answer("main", &json!([{"object": {"sha": COMMIT}}]));
            made.answer("tags", &json!([[{"ref": "refs/tags/v1.2.01"}], []]));
            made.list(
                "runs",
                "workflow_runs",
                &[
                    check_run("ci.yml", 3, Some("success")),
                    check_run("javac.yml", 4, Some("success")),
                ],
            );
            made.list(
                "releases",
                "workflow_runs",
                &[release_run(9, "Release 1.2.0")],
            );
            made.list(
                "jobs/9",
                "jobs",
                &[job("Ready", 1, None), job(SIGN_JOB, 1, None)],
            );
            for name in ENVIRONMENTS {
                made.answer(
                    &format!("environments/{name}"),
                    &json!([environment_of(name)]),
                );
                made.list(
                    &format!("branches/{name}"),
                    "branch_policies",
                    &[json!({"name": "main", "type": "branch"})],
                );
            }
            made
        }

        /// Writes the list of a target's notices, with these between two others.
        fn notices(&self, target: &str, middle: &str) {
            let part =
                |name: &str| format!("{name}\nlicense: MIT\n\n\n--- COPYRIGHT\nmusl and {name}\n");
            let list = [part("one 1.0.0"), middle.to_owned(), part("other 1.0.0")].join("\n\n");
            self.root
                .file(&format!("crates/ferrocup_cli/notices/{target}.txt"), list);
        }

        /// Writes the workflow of a release, with these names of jobs.
        fn stages(&self, names: &[&str]) {
            let jobs: Vec<String> = names
                .iter()
                .map(|name| format!("  job:\n    name: {name}\n    steps:\n      - name: Run\n"))
                .collect();
            let workflow = format!("name: Release\njobs:\n{}", jobs.concat());
            self.root.file(&format!("{WORKFLOWS}/{RELEASE}"), workflow);
        }

        fn answer(&self, name: &str, answer: &Value) {
            self.answers
                .file(&format!("{name}.json"), answer.to_string());
        }

        /// An answer with these entries, each on a page of its own.
        fn list(&self, name: &str, key: &str, entries: &[Value]) {
            let page = |entries: &[Value]| json!({"total_count": 0, key: entries});
            let mut pages: Vec<Value> = entries
                .iter()
                .map(|entry| page(std::slice::from_ref(entry)))
                .collect();
            if pages.is_empty() {
                pages.push(page(&[]));
            }
            for page in &mut pages {
                page["total_count"] = json!(entries.len());
            }
            self.answer(name, &Value::Array(pages));
        }

        fn ready(&self, kind: Kind) -> Result<Vec<String>, Failure> {
            ready(
                kind,
                VERSION,
                self.root.path(),
                self.answers.path(),
                &self.run,
            )
        }

        /// The one thing that keeps a release from starting. A dry run says it, and starts.
        #[track_caller]
        fn problem(&self) -> String {
            let Err(Failure::Refused(mut problems)) = self.ready(Kind::Release) else {
                panic!("the release may start");
            };
            assert_eq!(problems.len(), 1, "{problems:?}");
            let problem = problems.remove(0);
            assert_eq!(
                self.ready(Kind::DryRun),
                Ok(vec![
                    format!("a release would still need: {problem}"),
                    "a dry run of 1.2.0 may start".to_owned(),
                ])
            );
            problem
        }

        #[track_caller]
        fn refuses(&self, why: &str) {
            let problem = self.problem();
            assert!(problem.contains(why), "{problem}");
        }
    }

    fn environment_of(name: &str) -> Value {
        json!({
            "name": name,
            "can_admins_bypass": false,
            "protection_rules": [
                {"type": "branch_policy"},
                {
                    "type": "required_reviewers",
                    "prevent_self_review": false,
                    "reviewers": [{"type": "User", "reviewer": {"login": MAINTAINER}}],
                },
            ],
            "deployment_branch_policy": {
                "protected_branches": false,
                "custom_branch_policies": true,
            },
        })
    }

    #[test]
    fn a_release_starts_when_everything_is_there() {
        let made = Made::new();
        assert_eq!(
            made.ready(Kind::Release),
            Ok(vec!["1.2.0 may be released".to_owned()])
        );
        assert_eq!(
            made.ready(Kind::DryRun),
            Ok(vec!["a dry run of 1.2.0 may start".to_owned()])
        );
    }

    #[test]
    fn no_run_starts_for_another_version_than_the_one_in_cargo_toml() {
        let made = Made::new();
        for (version, why) in [
            ("1.2.1", "is 1.2.0, and not 1.2.1"),
            ("v1.2.0", "three numbers"),
        ] {
            for kind in [Kind::DryRun, Kind::Release] {
                let result = ready(
                    kind,
                    version,
                    made.root.path(),
                    made.answers.path(),
                    &made.run,
                );
                let Err(Failure::Refused(problems)) = result else {
                    panic!("{version} may start");
                };
                assert_eq!(problems.len(), 1);
                assert!(problems[0].contains(why), "{problems:?}");
            }
        }
    }

    #[test]
    fn a_release_is_of_the_newest_commit_of_main() {
        let mut made = Made::new();
        made.answer("main", &json!([{"object": {"sha": "another"}}]));
        made.refuses("is not the newest one of main");
        made.answer("main", &json!([{"message": "Not Found"}]));
        made.refuses("is not the newest one of main");
        let mut made_on_a_branch = Made::new();
        made_on_a_branch.run.reference = "refs/heads/other".to_owned();
        made_on_a_branch.refuses("not on main");
        // A commit that is not known is not equal to an answer that has none.
        made.run.commit = String::new();
        let Err(Failure::Refused(problems)) = made.ready(Kind::Release) else {
            panic!("the release may start");
        };
        assert!(problems[0].contains("is not the newest"), "{problems:?}");
    }

    #[test]
    fn every_workflow_that_is_waited_for_has_passed_on_the_commit() {
        let made = Made::new();
        let javac = check_run("javac.yml", 4, Some("success"));
        let with = |ci: &[Value]| {
            let mut runs = ci.to_vec();
            runs.push(javac.clone());
            made.list("runs", "workflow_runs", &runs);
        };
        with(&[]);
        made.refuses("ci.yml has not run");
        let good = check_run("ci.yml", 3, Some("success"));
        for (member, other) in [
            ("event", "pull_request"),
            ("head_branch", "other"),
            ("head_sha", "another"),
            ("path", ".github/workflows/other/ci.yml"),
        ] {
            let mut run = good.clone();
            run[member] = json!(other);
            with(&[run]);
            made.refuses("ci.yml has not run");
        }
        for conclusion in [Some("failure"), Some("cancelled"), Some("skipped"), None] {
            // The newest run counts, wherever it is in the list.
            with(&[check_run("ci.yml", 5, conclusion), good.clone()]);
            made.refuses("ci.yml on the commit has not passed");
        }
        let mut with_branch = good.clone();
        with_branch["path"] = json!(".github/workflows/ci.yml@main");
        with(&[check_run("ci.yml", 2, Some("failure")), with_branch]);
        assert!(made.ready(Kind::Release).is_ok());
        made.root.file(&format!("{WORKFLOWS}/new.yaml"), "");
        made.refuses("new.yaml has not run");
    }

    #[test]
    fn a_release_goes_through_every_stage() {
        let made = Made::new();
        for (missing, stage) in STAGES.iter().enumerate() {
            let mut names = STAGES.to_vec();
            names[missing] = "Another";
            made.stages(&names);
            made.refuses(&format!("no job for the stage {stage}"));
            // The jobs of a stage that is done once for each target.
            let more = format!("{stage} (one)");
            names[missing] = &more;
            made.stages(&names);
            if *stage == SIGN_JOB {
                made.refuses("no job for the stage Sign");
            } else {
                assert!(made.ready(Kind::Release).is_ok(), "{stage}");
            }
        }
    }

    /// The names that the checks look for are the ones that the workflow gives.
    #[test]
    fn the_workflow_names_a_run_and_the_environments_as_the_checks_do() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let workflow = read(&root, &format!("{WORKFLOWS}/{RELEASE}")).unwrap();
        let name = title("${{ inputs.version }}");
        let (word, version) = name.split_once(' ').unwrap();
        let line =
            format!("\nrun-name: ${{{{ inputs.dry-run && 'Dry run' || '{word}' }}}} {version}\n");
        assert!(workflow.contains(&line), "{line}");
        let environments = format!("for name in {}; do", ENVIRONMENTS.join(" "));
        assert!(workflow.contains(&environments), "{environments}");
        assert!(workflow.contains(&format!("actions/workflows/{RELEASE}/runs")));
        // It asks for the jobs of the runs that `never_signed` reads, by the same title. One that it left out
        // would be an answer that is missing, and so a refusal.
        let asked = format!(
            "$(jq --arg title \"{}\" --argjson this \"$GITHUB_RUN_ID\" \\\n              \
             '.[].workflow_runs[] | select(.id == $this or .display_title == $title) | .id' \\\n              \
             \"$answers/releases.json\"); do\n              ask \"jobs/$run\" ",
            title("$VERSION")
        );
        assert!(workflow.contains(&asked), "{asked}");
    }

    #[test]
    fn the_version_is_everywhere_it_has_to_be() {
        let made = Made::new();
        made.root
            .file("editors/vscode/package.json", r#"{"version": "1.1.0"}"#);
        made.refuses(r#"is "1.1.0", and not 1.2.0"#);
        let made = Made::new();
        made.root.file("CHANGELOG.md", "## 1.1.0\n");
        made.refuses("no heading `## 1.2.0`");
        made.root.remove("CHANGELOG.md");
        made.refuses("cannot read CHANGELOG.md");
    }

    #[test]
    fn a_musl_build_has_the_copyright_of_musl() {
        for target in ["aarch64-unknown-linux-musl", "x86_64-unknown-linux-musl"] {
            for musl in [
                "musl 1.2.5\nlicense: MIT\n\n\n--- LICENSE.txt: the same text as that of libm\n",
                "musl 1.2.5\nlicense: MIT\n",
                "",
            ] {
                let made = Made::new();
                made.notices(target, musl);
                made.refuses(&format!(
                    "{target}.txt has no `COPYRIGHT` file of musl's own"
                ));
            }
        }
        // The others hold nothing of musl.
        let made = Made::new();
        made.notices("x86_64-unknown-linux-gnu", GCC);
        assert!(made.ready(Kind::Release).is_ok());
    }

    #[test]
    fn a_glibc_build_and_a_windows_build_name_what_their_linkers_add() {
        for (target, item, what) in [
            ("aarch64-unknown-linux-gnu", GCC, "GCC's start files"),
            ("x86_64-unknown-linux-gnu", GCC, "GCC's start files"),
            ("aarch64-pc-windows-msvc", C_RUNTIME, "the C runtime"),
            ("x86_64-pc-windows-msvc", C_RUNTIME, "the C runtime"),
        ] {
            let (name, _) = item.split_once('\n').unwrap();
            for other in [
                String::new(),
                MUSL.to_owned(),
                // The words in the text of another item, and in its license.
                format!("another 1.0.0\nlicense: MIT\n\n\n--- COPYING\n{name}\nand more\n"),
                format!("another 1.0.0\nlicense: MIT\n\n\n--- {name}\ntext\n"),
                format!("another 1.0.0\nlicense: {name}\n"),
            ] {
                let made = Made::new();
                made.notices(target, &other);
                made.refuses(&format!("{target}.txt has no item for {what}"));
            }
        }
    }

    /// The one list that has the item shows how its name starts.
    #[test]
    fn the_list_of_the_arm64_glibc_build_names_gccs_files() {
        let list =
            include_str!("../../../../crates/ferrocup_cli/notices/aarch64-unknown-linux-gnu.txt");
        assert!(list.contains(&format!("\n\n{GCC}")));
    }

    #[test]
    fn a_version_that_has_a_tag_is_not_released_again() {
        let made = Made::new();
        made.answer(
            "tags",
            &json!([[{"ref": "refs/tags/v1.2.01"}], [{"ref": "refs/tags/v1.2.0"}]]),
        );
        made.refuses("the tag v1.2.0 is there already");
        made.answer("tags", &json!([{"message": "Not Found"}]));
        made.refuses("not a list of tags");
        made.answer("tags", &json!([]));
        made.refuses("not a list of pages");
    }

    #[test]
    fn a_version_that_may_have_been_signed_is_never_used_again() {
        let made = Made::new();
        let own = release_run(9, "Release 1.2.0");
        made.list(
            "releases",
            "workflow_runs",
            &[own.clone(), release_run(5, "Release 1.2.0")],
        );
        for conclusion in [Some("success"), Some("failure"), Some("cancelled"), None] {
            made.list(
                "jobs/5",
                "jobs",
                &[job("Ready", 1, None), job(SIGN_JOB, 1, conclusion)],
            );
            made.refuses("run 5 reached the signing of 1.2.0");
        }
        made.list("jobs/5", "jobs", &[job(SIGN_JOB, 1, Some("skipped"))]);
        assert!(made.ready(Kind::Release).is_ok());
        made.answers.remove("jobs/5.json");
        made.refuses("jobs/5.json");
        // This run may be a second start of one that signed.
        made.list("jobs/5", "jobs", &[job(SIGN_JOB, 1, Some("skipped"))]);
        made.answers.remove("jobs/9.json");
        made.refuses("jobs/9.json");
        made.list("jobs/9", "jobs", &[job(SIGN_JOB, 1, None)]);
        // Nothing says that these jobs are missing: the workflow does not ask for them.
        made.answers.remove("jobs/5.json");
        // A dry run, and a release of another version, used no key for this one.
        let others = [
            own,
            release_run(5, "Dry run 1.2.0"),
            release_run(6, "Release 1.1.0"),
        ];
        made.list("releases", "workflow_runs", &others);
        assert!(made.ready(Kind::Release).is_ok());
    }

    #[test]
    fn a_run_of_the_same_version_that_is_not_over_may_still_sign() {
        let made = Made::new();
        let mut other = release_run(5, "Release 1.2.0");
        other["status"] = json!("in_progress");
        made.list(
            "releases",
            "workflow_runs",
            &[release_run(9, "Release 1.2.0"), other],
        );
        // Its job that signs is not listed yet.
        made.list("jobs/5", "jobs", &[job("Ready", 1, Some("success"))]);
        made.refuses("run 5, for 1.2.0 too, is not over");
    }

    #[test]
    fn a_run_that_a_later_one_would_not_find_is_refused() {
        let made = Made::new();
        made.list(
            "releases",
            "workflow_runs",
            &[release_run(9, "Release v1.2.0")],
        );
        let Err(Failure::Refused(problems)) = made.ready(Kind::Release) else {
            panic!("the release may start");
        };
        assert!(problems[0].contains("this run is called"), "{problems:?}");
    }

    #[test]
    fn a_run_that_is_started_again_after_it_signed_is_refused() {
        let mut made = Made::new();
        made.run.attempt = 2;
        made.list(
            "jobs/9",
            "jobs",
            &[job(SIGN_JOB, 1, Some("skipped")), job(SIGN_JOB, 2, None)],
        );
        assert!(made.ready(Kind::Release).is_ok());
        made.list(
            "jobs/9",
            "jobs",
            &[job(SIGN_JOB, 1, Some("success")), job(SIGN_JOB, 2, None)],
        );
        made.refuses("run 9 reached the signing");
        let mut no_attempt = job(SIGN_JOB, 1, None);
        no_attempt["run_attempt"] = Value::Null;
        made.list("jobs/9", "jobs", &[no_attempt]);
        made.refuses("run 9 reached the signing");
    }

    #[test]
    fn a_list_that_is_not_whole_is_no_answer() {
        let made = Made::new();
        let runs = [release_run(9, "Release 1.2.0")];
        made.answer(
            "releases",
            &json!([{"total_count": 2, "workflow_runs": runs}]),
        );
        made.refuses("releases.json is not a whole list");
        made.answer("releases", &json!([{"message": "Not Found"}]));
        made.refuses("releases.json is not a whole list");
        made.list("releases", "workflow_runs", &[]);
        made.refuses("does not list this run");
        made.answers.file("releases.json", "not JSON");
        made.refuses("releases.json: ");
        made.list(
            "releases",
            "workflow_runs",
            &[json!({"id": 5, "display_title": null})],
        );
        made.refuses("no name for run 5");
    }

    #[test]
    fn the_extension_has_two_different_public_keys() {
        let made = Made::new();
        let keys = |text: &str| made.root.file("editors/vscode/src/keys.ts", text);
        let (one, other) = (a_key('A'), a_key('B'));
        for text in [
            "export const RELEASE_KEYS: readonly string[] = [];".to_owned(),
            one.clone(),
            format!("{one}{one}"),
            format!("{one}{other}{}", a_key('C')),
        ] {
            keys(&text);
            made.refuses("does not hold two different public keys");
        }
        keys(&format!("{one}{}", other.replace("BBBB", "BB")));
        made.refuses("not a public key on P-384");
        keys(&format!(
            "{one}{}",
            other.replace(P384, &"C".repeat(P384.len()))
        ));
        made.refuses("not a public key on P-384");
        keys(&format!("{one}{other}-----BEGIN PRIVATE KEY-----"));
        made.refuses("holds a private key");
        // The form in which a string has its line feeds.
        keys(&format!("{one}{other}").replace('\n', "\\n"));
        assert!(made.ready(Kind::Release).is_ok());
    }

    #[test]
    fn a_public_key_of_the_signing_tool_is_one_on_p_384() {
        let vectors = include_str!("../../sign/vectors.json");
        let vectors: Value = serde_json::from_str(vectors).unwrap();
        let public = text(&vectors, "/publicKey");
        assert_eq!(two_keys(&format!("{public}{}", a_key('A'))), None);
    }

    #[test]
    fn each_environment_waits_for_the_maintainer_and_takes_only_main() {
        for name in ENVIRONMENTS {
            let made = Made::new();
            let answer = format!("environments/{name}");
            let with = |change: &dyn Fn(&mut Value)| {
                let mut environment = environment_of(name);
                change(&mut environment);
                made.answer(&answer, &json!([environment]));
            };
            let user = json!({"type": "User", "reviewer": {"login": MAINTAINER}});
            for reviewers in [
                json!([]),
                json!([{"type": "Team"}]),
                json!([user, user]),
                json!([{"type": "User", "reviewer": {"login": "someone"}}]),
                json!(null),
            ] {
                with(&|environment| {
                    environment["protection_rules"][1]["reviewers"] = reviewers.clone();
                });
                made.refuses("does not wait for the approval");
            }
            with(&|environment| {
                environment["protection_rules"][1]["prevent_self_review"] = json!(true);
            });
            made.refuses("does not let the person who starts a run approve it");
            with(&|environment| environment["protection_rules"] = json!([]));
            made.refuses("does not wait for the approval");
            for bypass in [json!(true), json!(null)] {
                with(&|environment| environment["can_admins_bypass"] = bypass.clone());
                made.refuses("pass the approval by");
            }
            with(&|environment| environment["deployment_branch_policy"] = json!(null));
            made.refuses("does not take only the branch main");
            with(&|_| {});
            let main = json!({"name": "main", "type": "branch"});
            for branches in [
                vec![],
                vec![main.clone(), json!({"name": "other", "type": "branch"})],
                vec![json!({"name": "main", "type": "tag"})],
                vec![json!({"name": "*", "type": "branch"})],
            ] {
                made.list(&format!("branches/{name}"), "branch_policies", &branches);
                made.refuses("does not take only the branch main");
            }
            made.list(&format!("branches/{name}"), "branch_policies", &[main]);
            made.answer(&answer, &json!([{"message": "Not Found"}]));
            made.refuses("is not there");
            made.answers.remove(&format!("{answer}.json"));
            made.refuses(&answer);
        }
    }

    #[test]
    fn the_folder_of_the_workflows_has_a_check() {
        let made = Made::new();
        for workflow in ["ci.yml", "javac.yml"] {
            made.root.remove(&format!("{WORKFLOWS}/{workflow}"));
        }
        made.refuses("holds no check");
    }

    /// The workflow that a release waits for and that runs every night, and not for each push.
    const NIGHTLY: &str = "macos.yml";

    /// The newest run of a workflow on the commit decides. So a workflow that a push starts has no job that
    /// only runs at night: its run would pass without it, and hide a nightly run in which it failed.
    #[test]
    fn a_push_starts_every_check_but_the_nightly_one() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let waited_for = workflows(&root).unwrap();
        assert!(waited_for.iter().any(|name| name == NIGHTLY));
        for name in waited_for {
            let workflow = read(&root, &format!("{WORKFLOWS}/{name}")).unwrap();
            let nightly = name == NIGHTLY;
            let code: Vec<&str> = workflow
                .lines()
                .filter(|line| !line.trim().starts_with('#'))
                .collect();
            let code = code.join("\n");
            // What follows is another trigger, and not a filter that would leave a push out.
            let every_push = code.contains("\n  push:\n    branches: [main]\n  pull_request:\n");
            assert_eq!(every_push, !nightly, "{name}");
            assert_eq!(code.contains("push:"), !nightly, "{name}");
            assert_eq!(code.contains("\n  schedule:\n"), nightly, "{name}");
            assert!(
                code.contains("\n  workflow_dispatch:\n") || name == "ci.yml",
                "{name}"
            );
            // The name of every such runner, GitHub's or Namespace's, has this in it.
            assert_eq!(code.contains("macos-"), nightly, "{name}");
            assert!(!workflow.contains("-intel"), "{name}");
            // With it, a check would write what it has to compare with.
            assert!(!workflow.contains("UPDATE_EXPECT"), "{name}");
        }
        let macos = read(&root, &format!("{WORKFLOWS}/macos.yml")).unwrap();
        assert!(macos.contains("\n    runs-on: namespace-profile-macos-26-arm\n"));
        for recipe in [
            "check",
            "test-in-editor",
            "parser-limits",
            "test-playground",
        ] {
            let row = |line: &str| {
                let line = line.trim();
                line.starts_with("- {") && line.ends_with(&format!(", recipe: {recipe} }}"))
            };
            assert!(macos.lines().any(row), "{recipe}");
        }
    }

    /// The default checks of ci.yml are in several jobs, which name their recipes. So a recipe that joins
    /// `just check` has to join one of them too, or no change would be checked with it.
    #[test]
    fn the_jobs_of_the_default_checks_run_each_line_of_just_check_once() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let justfile = read(&root, "justfile").unwrap();
        // A recipe that `check` depended on would be on no line.
        let (_, recipe) = justfile.split_once("\ncheck:\n").unwrap();
        let (recipe, _) = recipe.split_once("\n# ").unwrap();
        let (before, rest) = recipe.split_once("<<'END' || status=1\n").unwrap();
        let (listed, after) = rest.split_once("    END\n").unwrap();
        let mut lines: Vec<&str> = listed.lines().map(str::trim).collect();
        // CI runs the lines alone. So a check that the recipe ran by other means would be left out there.
        expect![[r#"
                #!/bin/sh
            set -eu
            # rustup installs a toolchain that is missing when it is first used, so that is done before the rest.
            cargo --version > /dev/null
            (cd tools/nightly && cargo --version > /dev/null)
            # A folder of its own for each run, because two may run in one checkout.
            out=$(mktemp -d)
            trap 'rm -r "$out"' EXIT
            status=0
            xargs -P 8 -I "{}" "{{ just_executable() }}" run-checks "$out" "{}" <the lines>
            # The output of what failed may be far above, under that of the others.
            for failed in "$out"/*.failed; do
                [ -e "$failed" ] || continue
                echo "failed: just $(cat "$failed")" >&2
                status=1
            done
            exit $status
        "#]].assert_eq(&format!("{before}<the lines>\n{after}").replace("\n    ", "\n"));

        let workflow = read(&root, &format!("{WORKFLOWS}/ci.yml")).unwrap();
        let job = job_of(&workflow, "check");
        let (_, listed) = job.split_once("\n        checks:\n").unwrap();
        let mut run = Vec::new();
        for group in listed
            .lines()
            .map_while(|line| line.strip_prefix("          - "))
        {
            let mut rest = group;
            while !rest.is_empty() {
                let (line, after) = lines
                    .iter()
                    .find_map(|line| {
                        let after = rest.strip_prefix(*line)?;
                        let whole = after.is_empty() || after.starts_with(' ');
                        whole.then(|| (*line, after.trim_start()))
                    })
                    .unwrap_or_else(|| panic!("no line of `just check` starts `{rest}`"));
                run.push(line);
                rest = after;
            }
        }
        run.sort_unstable();
        lines.sort_unstable();
        assert_eq!(run, lines);

        // Each job of the matrix runs what it names, on both systems.
        for whole in [
            "      - run: just ${{ matrix.checks }}",
            "        os: [ubuntu-latest, windows-latest]",
            "    runs-on: ${{ matrix.os }}",
            "        shell: bash",
        ] {
            assert!(job.lines().any(|line| line == whole), "{whole}");
        }
        assert_eq!(job.matches("shell:").count(), 1);
        for part in ["continue-on-error", "||", "exclude:", "include:"] {
            assert!(!job.contains(part), "{part}");
        }
        assert_eq!(
            job.matches("if: ").count(),
            job.matches("save-if: ").count()
        );
        let lists = job_of(&workflow, "lists");
        assert!(lists.contains(" the_jobs_of_the_default_checks | tee result\n"));
    }

    /// A job of a workflow, without the comments in it.
    fn job_of(workflow: &str, name: &str) -> String {
        let (_, job) = workflow.split_once(&format!("\n  {name}:\n")).unwrap();
        let lines = job
            .lines()
            .take_while(|line| line.is_empty() || line.starts_with("   "))
            .filter(|line| !line.trim().starts_with('#'));
        lines.collect::<Vec<_>>().join("\n")
    }

    /// Nothing leaves out a step of this job, or takes a failure for a pass.
    fn runs_whole(job: &str, conditions: usize) {
        assert!(job.contains("\n    runs-on: ubuntu-latest\n"));
        assert_eq!(job.matches("if: ").count(), conditions);
        for part in ["continue-on-error", "||", "exclude:", "include:"] {
            assert!(!job.contains(part), "{part}");
        }
    }

    #[test]
    fn a_release_waits_for_both_checks_of_the_formatter_on_the_corpus() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let waited_for = workflows(&root).unwrap();
        assert!(waited_for.iter().any(|name| name == "corpus.yml"));
        let workflow = read(&root, &format!("{WORKFLOWS}/corpus.yml")).unwrap();
        let job = job_of(&workflow, "corpus");
        for recipe in ["format-corpus", "compare-corpus"] {
            let step = format!("      - run: just {recipe}");
            assert!(job.lines().any(|line| line == step), "{recipe}");
        }
        runs_whole(&job, 0);
    }

    /// Every fuzz target runs for 3 minutes. The workflow passes over a commit by the same steps as the
    /// one on macOS, which look at its own runs.
    #[test]
    fn every_fuzz_target_runs_at_night_and_holds_up_no_release() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let of = |name: &str| read(&root, &format!("{WORKFLOWS}/{name}")).unwrap();
        let (macos, nightly) = (of(NIGHTLY), of(FUZZ));
        assert!(!workflows(&root).unwrap().iter().any(|name| name == FUZZ));
        assert!(nightly.contains("\n  schedule:\n") && !nightly.contains("push:"));
        assert_eq!(
            job_of(&nightly, "needed"),
            job_of(&macos, "needed").replace("/macos.yml/", "/fuzz.yml/")
        );

        let fuzz = job_of(&nightly, "fuzz");
        let (_, listed) = fuzz.split_once("\n        target:\n").unwrap();
        let listed: Vec<String> = listed
            .lines()
            .map_while(|line| line.strip_prefix("          - "))
            .map(str::to_owned)
            .collect();
        let folder = root.join("tools/nightly/fuzz/fuzz_targets");
        let mut targets: Vec<String> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .map(|name| name.strip_suffix(".rs").unwrap().to_owned())
            .collect();
        targets.sort();
        assert_eq!(listed, targets);
        assert!(fuzz.contains("\n      - run: just fuzz ${{ matrix.target }} 180\n"));
        // The one step that needs a failure keeps the input of the fuzz target.
        let kept = "\n      - if: failure()\n        uses: actions/upload-artifact@";
        assert_eq!(fuzz.matches(kept).count(), 1);
        assert!(fuzz.contains("\n    if: needs.needed.outputs.needed == 'true'\n"));
        runs_whole(&fuzz, 2);
    }

    /// A file that a release does not wait for has to be there, so that a new name is noticed.
    #[test]
    fn the_workflows_that_are_not_waited_for_are_there() {
        let workflows = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../..")
            .join(WORKFLOWS);
        for name in NOT_WAITED_FOR {
            assert!(workflows.join(name).is_file(), "{name}");
        }
    }
}
