//! What the workflow that makes a release has to agree on with this tool.

use crate::files::{self, TARGETS};
use crate::{runs, traces};

const WORKFLOW: &str = include_str!("../../../../.github/workflows/release.yml");

/// The Mac with ARM64, which is one of Namespace's.
const MAC: &str = "namespace-profile-macos-26-arm";

/// The lines of one job. A long value is on lines of its own.
fn job(name: &str) -> Vec<&'static str> {
    let (_, job) = WORKFLOW.split_once(&format!("\n  {name}:\n")).unwrap();
    job.lines()
        .take_while(|line| line.is_empty() || line.starts_with("   "))
        .collect()
}

/// The text of a job without its comments, with one space where it has any.
fn words(job: &[&str]) -> String {
    let text = code(job.iter().copied()).join(" ").replace(">-", "");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn code<'a>(lines: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    lines.filter(|line| !line.trim().starts_with('#')).collect()
}

/// The job that builds has every target once, and hands on the hash of each file.
#[test]
fn every_target_is_built() {
    let jobs = ["build-others", "build-macos"].map(job);
    let mut targets: Vec<&str> = jobs
        .iter()
        .flatten()
        .filter_map(|line| line.trim().strip_prefix("- { target: ")?.split(',').next())
        .collect();
    targets.sort_unstable();
    assert_eq!(targets, TARGETS);
    let outputs = files::of_builds().map(|(output, _)| output);
    handed_on("build", &outputs.collect::<Vec<_>>());
}

/// A job may set any output that it declares, and a program that it runs may too. So the one that makes or
/// runs what is made on Namespace's machines declares the hashes for that and no other, and the later jobs
/// take each hash from the job that made the file.
fn handed_on(stage: &str, outputs: &[String]) {
    let declared = |name: &str| {
        let words = words(&job(name));
        let (_, rest) = words.split_once(" outputs: ").unwrap();
        let (rest, _) = rest.split_once(" steps: ").unwrap();
        let (outputs, _) = rest.split_once(" defaults: ").unwrap_or((rest, ""));
        outputs.to_owned()
    };
    let (mut others, mut macos, mut all) = (Vec::new(), Vec::new(), Vec::new());
    for output in outputs {
        let (made, by) = if output.ends_with("-apple-darwin") {
            (&mut macos, "macos")
        } else {
            (&mut others, "others")
        };
        made.push(format!(
            "{output}: ${{{{ steps.{stage}.outputs.{output} }}}}"
        ));
        all.push(format!(
            "{output}: ${{{{ needs.{stage}-{by}.outputs.{output} }}}}"
        ));
    }
    for (job, mut expected) in [
        (format!("{stage}-others"), others),
        (format!("{stage}-macos"), macos),
        (stage.to_owned(), all),
    ] {
        let declared = declared(&job).replace(" }} ", " }}\n");
        let mut declared: Vec<&str> = declared.lines().collect();
        declared.sort_unstable();
        expected.sort_unstable();
        assert_eq!(declared, expected, "{job}");
    }
    let hashes = words(&job(stage));
    assert!(hashes.contains(&format!(
        " needs: [{stage}-others, {stage}-macos] runs-on: ubuntu-24.04 "
    )));
    assert!(!hashes.contains(" if: "));
    assert!(words(&job(&format!("{stage}-macos"))).ends_with(&format!(" steps: *{stage}")));
}

/// The Run stage has the twelve runs, each on the runner that built, but for macOS on x86-64: that build
/// is made on ARM64 and run on its own CPU. The runs in a container have no network. Check compares them,
/// the archives wait for that, and what signs waits for the archives.
#[test]
fn every_run_is_made() {
    let both =
        |stage: &str| ["others", "macos"].map(|part| words(&job(&format!("{stage}-{part}"))));
    let build = both("build").join(" ");
    let jobs = both("run");
    let matrix = jobs.each_ref().map(|job| {
        let (_, matrix) = job.split_once(" include: ").unwrap();
        matrix.split_once(" runs-on: ").unwrap().0
    });
    let matrix = matrix.join(" ");
    let job = &jobs[0];
    let mut made = Vec::new();
    for entry in matrix.split("- ").skip(1) {
        let entry = entry.trim().trim_start_matches("{ ").trim_end_matches(" }");
        let value = |key: &str| {
            let (_, rest) = entry.split_once(&format!("{key}: "))?;
            rest.split([',', ' '])
                .next()
                .filter(|&value| value != "\"\"")
        };
        let target = value("target").unwrap();
        let runner = value("runner").unwrap();
        let built_on = if target == "x86_64-apple-darwin" {
            assert_eq!(runner, "macos-26-intel");
            MAC
        } else {
            runner
        };
        let on = format!("- {{ target: {target}, runner: {built_on} }}");
        assert!(build.contains(&on), "{on}");
        let run = format!("{target}{}", value("system").unwrap_or_default());
        assert_eq!(value("system").is_some(), value("image").is_some(), "{run}");
        if let Some(image) = value("image") {
            let (name, digest) = image.split_once("@sha256:").unwrap();
            assert_eq!(run, format!("{target}-{name}"));
            assert_eq!(digest.len(), 64, "{image}");
            // A glibc build is made and run in the same image.
            assert_eq!(
                build.contains(&format!(" IMAGE: {image} ")),
                name == "almalinux"
            );
        }
        made.push(run);
    }
    made.sort_unstable();
    let mut runs: Vec<String> = runs::names().collect();
    runs.sort_unstable();
    assert_eq!(made, runs);
    let traces = traces::targets().map(|target| format!("trace-{target}"));
    let outputs = runs.iter().map(|run| format!("run-{run}")).chain(traces);
    handed_on("run", &outputs.collect::<Vec<_>>());
    assert!(job.contains(" run=(docker run --rm --network none "));
    assert!(job.contains(" include-hidden-files: true "));
    let check = words(&self::job("check"));
    assert!(check.contains(" needs: run "));
    assert!(check.contains("--package ferrocup_tool_release -- compare \"$VERSION\" runs"));
    for part in [" if: ", "||", "continue-on-error"] {
        assert!(!check.contains(part), "{part}");
    }
    assert!(
        words(&self::job("pack"))
            .contains(" needs: [build, run, check, check-builds, check-traces] ")
    );
    for name in ["sign", "sign-dry-run"] {
        let needs = " needs: [ready-to-sign, build, signing-tool, pack, pack-extension] ";
        assert!(words(&self::job(name)).contains(needs), "{name}");
    }
}

/// The only Mac of GitHub's is the one with x86-64, where the build for it runs. GitHub often has none with
/// ARM64 to give. No job that Namespace runs can sign or publish: each may only read the repository.
#[test]
fn one_job_needs_a_mac_of_githubs() {
    // The first two hold everything for macOS, and `handed_on` says what they declare.
    let on_namespace = ["build-macos", "run-macos", "check-builds", "verify"];
    let all = code(WORKFLOW.lines()).join("\n");
    let asked = |label: &str| all.matches(label).count();
    assert_eq!(asked(MAC), 5);
    assert_eq!(asked("namespace-profile"), 5);
    assert_eq!(asked(" macos-26-intel\n"), 1);
    assert_eq!(asked("macos-"), 6);
    let in_these = on_namespace.map(|name| words(&job(name)).matches("namespace-profile").count());
    assert_eq!(in_these.iter().sum::<usize>(), 5);
    assert!(words(&job("run-macos")).contains(" runner: macos-26-intel "));
    for name in on_namespace {
        let job = words(&job(name));
        assert!(job.contains(MAC), "{name}");
        assert_eq!(
            job.contains(" outputs: "),
            name.ends_with("-macos"),
            "{name}"
        );
        assert!(job.contains(" permissions: contents: read "), "{name}");
        for part in ["secrets.", ": write", "environment:"] {
            assert!(!job.contains(part), "{name}: {part}");
        }
    }
}

/// Each native run on Linux is traced, with the calls that the check knows, and the archives wait for the
/// check of the traces.
#[test]
fn no_run_uses_the_network() {
    let run = words(&job("run-others"));
    let in_order = [
        "if [ -z \"$IMAGE\" ] && [[ \"$TARGET\" == *-linux-* ]]; then if ! command -v strace; then ",
        " sudo apt-get install --yes strace=6.8-0ubuntu2 fi strace --version mkdir traces run=(strace --follow-forks \
         --output=\"traces/$TARGET\" \"--trace=%network,io_uring_setup,execve,execveat,exit_group\" \
         \"${run[@]}\") fi \"${run[@]}\" ",
        " traced \"$TARGET\" traces | tee -a \"$GITHUB_OUTPUT\" fi ",
        " - if: ${{ !matrix.image && contains(matrix.target, '-linux-') }} uses: actions/upload-artifact@",
        " name: trace-${{ matrix.target }} path: traces/ if-no-files-found: error ",
    ];
    let places = in_order.map(|part| {
        assert_eq!(run.matches(part).count(), 1, "{part}");
        run.find(part)
    });
    assert!(places.is_sorted());
    let check = words(&job("check-traces"));
    assert!(check.contains(" needs: run "));
    assert!(check.contains(" pattern: trace-* path: traces/ merge-multiple: true "));
    assert!(check.ends_with("--package ferrocup_tool_release -- traces runs traces"));
    for part in [" if: ", "||", "continue-on-error"] {
        assert!(!check.contains(part), "{part}");
    }
}

/// Every build but the musl ones, which need nothing of a system, is checked for what it needs, and the
/// archives wait for that.
#[test]
fn what_a_build_needs_is_checked() {
    let lines = job("check-builds");
    let mut checked: Vec<&str> = lines
        .iter()
        .filter_map(|line| line.trim().strip_prefix("targets: "))
        .flat_map(str::split_whitespace)
        .collect();
    checked.sort_unstable();
    let targets = TARGETS
        .into_iter()
        .filter(|target| !target.ends_with("-linux-musl"));
    assert_eq!(checked, targets.collect::<Vec<_>>());
    let check = words(&lines);
    assert!(check.contains(" TARGETS: ${{ matrix.targets }} "));
    assert!(check.ends_with(
        " read -ra targets <<< \"$TARGETS\" cargo run --quiet --locked --manifest-path \
         tools/stable/Cargo.toml \\ --package ferrocup_tool_release -- check builds \"${targets[@]}\""
    ));
    for part in [" if: ", "||", "continue-on-error"] {
        assert!(!check.contains(part), "{part}");
    }
}

#[test]
fn every_target_is_signed() {
    let targets = format!(" TARGETS: {} steps: ", TARGETS.join(" "));
    for name in ["sign", "sign-dry-run"] {
        assert!(words(&job(name)).contains(&targets), "{name}");
    }
}

/// Only the job that signs reads the key, once the job before it has checked this very start of the run,
/// and it builds nothing.
#[test]
fn one_job_reads_the_key() {
    let sign = words(&job("sign"));
    let key = "FERROCUP_SIGNING_KEY: ${{ secrets.FERROCUP_SIGNING_KEY }}";
    for (part, count) in [
        (key, 1),
        ("secrets", 1),
        ("environment: release-sign ", 1),
        (
            "needs.ready-to-sign.outputs.attempt == github.run_attempt }}",
            1,
        ),
        ("!inputs.dry-run && ", 1),
        ("cargo", 0),
        ("cache", 0),
        ("checkout", 0),
    ] {
        assert_eq!(sign.matches(part).count(), count, "{part}");
    }
    let ready = words(&job("ready"));
    // In any form. Ready names the environments to ask GitHub about them.
    let code = code(WORKFLOW.lines()).join("\n");
    assert_eq!(code.matches("secrets").count(), 1);
    assert_eq!(code.matches("release-sign").count(), 2);
    assert_eq!(ready.matches("release-sign").count(), 1);
    let dry_run = words(&job("sign-dry-run"));
    assert!(dry_run.contains(" if: ${{ inputs.dry-run }} "));
    assert!(!dry_run.contains("secrets") && !dry_run.contains("environment"));
}

/// "Re-run failed jobs" keeps the jobs that passed. So what Ready checks is checked again after everything
/// else that comes before the key, by the same steps, and never passed over.
#[test]
fn ready_checks_again_before_signing() {
    let ready = job("ready");
    assert!(ready.contains(&"    steps: &ready"));
    let ready = words(&ready);
    // The whole step, so that nothing in it lets a refusal pass.
    assert!(ready.contains(
        " - name: Check that the run may start run: | cargo run --quiet --locked --manifest-path \
         tools/stable/Cargo.toml \\ --package ferrocup_tool_release -- ready \"$KIND\" \"$VERSION\" \
         \"$RUNNER_TEMP/answers\" - uses: "
    ));
    assert!(!ready.contains(" if: "));
    assert_eq!(ready.matches("continue-on-error").count(), 1);
    assert!(ready.ends_with(" continue-on-error: ${{ inputs.dry-run }} run: just advisories"));
    // Without the filter, GitHub leaves out the jobs of the earlier starts, and a Sign among them.
    assert!(
        ready.contains(" ask \"jobs/$run\" \"actions/runs/$run/jobs?filter=all&per_page=100\" ")
    );
    // The rest of the second job, which has the same steps.
    assert_eq!(
        words(&job("ready-to-sign")),
        "name: Ready (before signing) needs: [ready, build, signing-tool, pack, pack-extension] \
         runs-on: ubuntu-24.04 timeout-minutes: 15 permissions: contents: read actions: read \
         outputs: attempt: ${{ github.run_attempt }} steps: *ready"
    );
    // A run in which only Sign was started again fails, and does not look like a release.
    let not_ready = words(&job("not-ready"));
    assert!(not_ready.contains(
        " needs: [ready-to-sign, sign] if: ${{ !cancelled() && !inputs.dry-run && \
         needs.sign.result == 'skipped' && needs.ready-to-sign.result == 'success' && \
         needs.ready-to-sign.outputs.attempt != github.run_attempt }} runs-on: "
    ));
    assert!(not_ready.ends_with(" exit 1"));
}

/// What a dry run tries is what a release does: the two jobs differ only in where the key is from.
#[test]
fn a_dry_run_signs_as_a_release_does() {
    let steps = |name| {
        let words = words(&job(name));
        let (_, steps) = words.split_once(" steps: ").unwrap();
        steps.to_owned()
    };
    let (sign, dry_run) = (steps("sign"), steps("sign-dry-run"));
    let (before, after) = sign.split_once("- name: Sign ").unwrap();
    assert!(dry_run.starts_with(before));
    let (_, signing) = after.split_once(" run: | ").unwrap();
    assert!(signing.starts_with("for target in $TARGETS; do "));
    assert!(dry_run.ends_with(signing));
}

/// The extension's package is made by code from npm, so in a job with nothing else of the release. A
/// package that the check refuses is one before the key is used, and every later job gets its hash.
#[test]
fn the_package_is_checked_before_a_version_is_signed() {
    let package = words(&job("pack-extension"));
    let steps = [
        "pnpm install --frozen-lockfile",
        "node editors/vscode/scripts/package.ts \"$seconds\" package",
        // Nothing between the two takes a refusal for a pass.
        "--package ferrocup_tool_release -- package \"$KIND\" \"$VERSION\" \"package/$name\" \
         sums=\"$(cd package && sha256sum \"$name\")\"",
        "uses: actions/upload-artifact@",
    ];
    let places = steps.map(|step| {
        assert_eq!(package.matches(step).count(), 1, "{step}");
        package.find(step)
    });
    assert!(places.is_sorted());
    assert!(package.contains(&format!("name=\"{}\"", files::package("$VERSION"))));
    for part in ["download-artifact", "continue-on-error", "||", " if: "] {
        assert!(!package.contains(part), "{part}");
    }
    // A job waits for the ones it needs, and runs after a failure only if its condition says so.
    for (name, condition) in [
        (
            "sign",
            "if: ${{ !inputs.dry-run && needs.ready-to-sign.outputs.attempt == github.run_attempt }} \
             environment:",
        ),
        ("sign-dry-run", "if: ${{ inputs.dry-run }} runs-on:"),
    ] {
        assert!(words(&job(name)).contains(condition), "{name}");
    }
    for name in ["sign", "sign-dry-run", "verify", "release-files"] {
        let job = words(&job(name));
        let (_, needs) = job.split_once(" needs: [").unwrap();
        let (needs, _) = needs.split_once(']').unwrap();
        assert!(
            needs.split(", ").any(|need| need == "pack-extension"),
            "{name}"
        );
    }
    for name in ["verify", "release-files"] {
        assert!(words(&job(name)).contains("${{ needs.pack-extension.outputs.sums }}"));
    }
    // Beside this job, each one that publishes to a registry installs its tool.
    assert_eq!(WORKFLOW.matches("pnpm install").count(), 3);
}

/// Only the job that publishes may write to the repository, and it waits for the maintainer.
#[test]
fn one_job_publishes() {
    let publish = words(&job("publish"));
    assert!(publish.contains(" if: ${{ !cancelled() && !inputs.dry-run && "));
    assert!(publish.contains(" && needs.release-files.result == 'success' }} "));
    assert!(publish.contains(" environment: release-publish "));
    let writes = |text: &str| text.matches(": write").count();
    assert_eq!(writes(&publish), 3);
    // The two jobs that publish the extension ask for `id-token` alone.
    assert_eq!(writes(&code(WORKFLOW.lines()).join("\n")), 5);
    for part in ["checkout", "cargo", "cache"] {
        assert!(!publish.contains(part), "{part}");
    }
}

/// Each registry has one job, which waits until the release is public and for the maintainer. It can get a
/// credential for its registry, so it builds nothing, and runs nothing of npm's but the tool that
/// publishes, which gets the package that was checked.
#[test]
fn the_extension_goes_to_each_registry_last() {
    let package = files::package("$VERSION");
    let mut jobs = Vec::new();
    for (name, publishes) in [
        ("extension-marketplace", "vsce publish --oidc"),
        ("extension-open-vsx", "ovsx publish --trusted-publishing"),
    ] {
        let job = words(&job(name));
        let (before, steps) = job.split_once(" steps: ").unwrap();
        // All of it, so that nothing is added that both jobs would share.
        let (_, before) = before.split_once(" needs: ").unwrap();
        assert_eq!(
            before,
            "[pack-extension, publish] if: ${{ !cancelled() && !inputs.dry-run && \
             needs.publish.result == 'success' }} environment: release-registries \
             runs-on: ubuntu-24.04 timeout-minutes: 15 permissions: contents: read id-token: write \
             defaults: run: shell: bash",
            "{name}"
        );
        let publish = format!(
            "pnpm exec {publishes} \\ --packagePath \"$GITHUB_WORKSPACE/package/{package}\""
        );
        let in_order = [
            "persist-credentials: false",
            "pnpm install --frozen-lockfile",
            "name: extension-package path: package/",
            "SUMS: ${{ needs.pack-extension.outputs.sums }}",
            // `words` leaves one of the two spaces.
            &format!("echo \"${{SUMS%% *}} {package}\" | sha256sum --check --strict "),
            &publish,
        ];
        let places = in_order.map(|step| {
            assert_eq!(steps.matches(step).count(), 1, "{name}: {step}");
            steps.find(step)
        });
        assert!(places.is_sorted(), "{name}");
        assert!(steps.ends_with(&publish), "{name}");
        for (part, count) in [("pnpm ", 2), ("run: ", 3), ("uses: ", 4), ("env: ", 1)] {
            assert_eq!(steps.matches(part).count(), count, "{name}: {part}");
        }
        for part in [
            "secrets",
            "cargo",
            " node ",
            "continue-on-error",
            "||",
            " if: ",
            "GH_TOKEN",
        ] {
            assert!(!steps.contains(part), "{name}: {part}");
        }
        assert_eq!(WORKFLOW.matches(publishes).count(), 1, "{publishes}");
        // What the two do is the same but for the tool.
        jobs.push(steps.replace(publishes, ""));
    }
    jobs.dedup();
    assert_eq!(jobs.len(), 1, "{jobs:?}");
    // Both tools take the address of a registry from a variable, and nothing sets one.
    let all = code(WORKFLOW.lines()).join("\n");
    assert!(!all.contains("VSCE_") && !all.contains("OVSX_"));
    // No other job names the environment. Ready asks GitHub about it.
    assert_eq!(
        code(WORKFLOW.lines())
            .join("\n")
            .matches("release-registries")
            .count(),
        3
    );
}

/// Every file and the attestations are there before anything is public.
#[test]
fn a_release_is_public_last() {
    let publish = words(&job("publish"));
    let steps = [
        "sha256sum --check --strict SHA256SUMS",
        "gh release create \"$tag\" --draft --target \"$GITHUB_SHA\" ",
        "uses: actions/attest@",
        "gh release edit \"$tag\" --draft=false",
    ];
    let places = steps.map(|step| {
        assert_eq!(publish.matches(step).count(), 1, "{step}");
        publish.find(step)
    });
    assert!(places.is_sorted());
    assert_eq!(WORKFLOW.matches("gh release ").count(), 2);
}
