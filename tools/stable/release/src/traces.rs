//! What the traced runs did: a part of the Check stage.
//!
//! `strace` writes down the calls that a run on Linux makes of the system. The workflow asks it for the
//! ones that use the network and the ones that start a program or end one. `ferr` makes none of the first.
//! The others show that all of the run was traced, because a trace without a network call would look
//! the same as one that was never made.
//!
//! Every call in a trace that is not known to be harmless is refused, so this module needs no list of the
//! ones that use the network. Which those are is `strace`'s to say. The programs that the script starts beside `ferr` have no use for it either.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::files::{self, TARGETS};
use crate::runs::Kept;

/// The calls that are asked for beside those that use the network, and that a run may make.
/// `io_uring_setup` is asked for too, because what is done through it is no call of its own.
const MAY_MAKE: [&str; 3] = ["execve", "execveat", "exit_group"];

/// What `strace` writes when a process was ended before it could ask which call the process was about to
/// make. The call was not made. It happens to the threads of a program that ends.
const NEVER_MADE: &str = "???( <unfinished ...>";

/// The targets whose run on their own system is traced.
pub(crate) fn targets() -> impl Iterator<Item = &'static str> {
    TARGETS
        .into_iter()
        .filter(|target| target.contains("-linux-"))
}

/// The line that makes the hash of the trace of the run of `target` an output of a job.
pub(crate) fn output(target: &str, folder: &Path) -> Result<String, String> {
    if !targets().any(|traced| traced == target) {
        return Err(format!("the run of {target:?} is not traced"));
    }
    let trace = files::read(&folder.join(target))?;
    Ok(format!("trace-{target}={}", files::sha256(&trace)))
}

/// Checks the four traces in `folder`, and gives everything that is wrong. `outputs` is the outputs of
/// the jobs that made them, as a JSON object, and `runs` has what each run kept.
pub(crate) fn check(
    folder: &Path,
    outputs: &str,
    runs: &BTreeMap<String, Kept>,
) -> Result<Vec<String>, String> {
    let outputs: serde_json::Value = serde_json::from_str(outputs)
        .map_err(|error| format!("the hashes of the traces: {error}"))?;
    let mut problems = Vec::new();
    for target in targets() {
        let given = outputs
            .get(format!("trace-{target}"))
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| format!("no job gave the hash of the trace of {target}"))?;
        let trace = files::read(&folder.join(target))?;
        if files::sha256(&trace) != given {
            return Err(format!(
                "the trace of {target} is not the file that its job made"
            ));
        }
        let kept = runs
            .get(target)
            .ok_or_else(|| format!("there is no run {target}"))?;
        // A run keeps one of these for each time it starts `ferr`.
        let commands = kept
            .keys()
            .filter(|path| Path::new(path).extension().is_some_and(|end| end == "code"))
            .count();
        // A name of a file in it can hold any byte.
        let trace = String::from_utf8_lossy(&trace);
        problems.extend(
            wrong(&trace, &files::binary(target), commands)
                .into_iter()
                .map(|problem| format!("{target}: {problem}")),
        );
    }
    Ok(problems)
}

/// What is wrong with one trace. Each line has the number of a process, and then a call, the rest of a
/// call that another line began, a signal, or the end of the process. `commands` is how often the
/// run started `binary`.
fn wrong(trace: &str, binary: &str, commands: usize) -> Vec<String> {
    let mut problems = Vec::new();
    // The processes whose end has still to come. The system can use the number of one that ended again.
    let mut running = BTreeSet::new();
    let mut started = 0;
    // The processes that were ended before a call.
    let mut cut = BTreeSet::new();
    // The processes that asked to become `binary`, and have no answer yet.
    let mut asked = BTreeSet::new();
    for line in trace.lines() {
        let Some((process, event)) = line
            .split_once(' ')
            .filter(|(process, _)| process.parse::<u32>().is_ok())
        else {
            problems.push(format!("{line:?} is not a line of a trace"));
            continue;
        };
        let event = event.trim_start();
        if event.starts_with("+++ ") {
            running.remove(process);
            cut.remove(process);
            asked.remove(process);
            continue;
        }
        running.insert(process);
        if cut.contains(process) {
            problems.push(format!(
                "it made a call that the trace does not name: {event}"
            ));
        }
        if event == NEVER_MADE {
            cut.insert(process);
            continue;
        }
        if event.starts_with("--- ") {
            continue;
        }
        let call = event.strip_prefix("<... ").map_or_else(
            || event.split_once('(').map(|(call, _)| call),
            |rest| rest.split_once(" resumed>").map(|(call, _)| call),
        );
        match call {
            Some(call) if MAY_MAKE.contains(&call) => {}
            Some(call) => problems.push(format!("it made the call {call}: {event}")),
            None => problems.push(format!("{line:?} is not a line of a trace")),
        }
        // The program that a process starts is the first thing in the brackets, with its whole path.
        let program = event
            .strip_prefix("execve(\"")
            .and_then(|rest| rest.split_once('"'))
            .map(|(program, _)| program);
        if program.is_some_and(|program| program.rsplit('/').next() == Some(binary)) {
            asked.insert(process);
        }
        // The system can refuse to start a program. The answer can be on a line of its own.
        if !event.ends_with(" <unfinished ...>") && asked.remove(process) && event.ends_with(" = 0")
        {
            started += 1;
        }
    }
    if commands == 0 || started != commands {
        problems.push(format!(
            "it shows {started} starts of {binary}, and the run has {commands}"
        ));
    }
    for process in running {
        problems.push(format!("it does not show the end of process {process}"));
    }
    problems
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::testing::Folder;

    /// The trace of a real run of the build, made with `strace` 6.8 on Ubuntu 24.04.
    const TRACE: &str = include_str!("../outputs/aarch64-unknown-linux-gnu.strace.txt");
    /// The trace of `getent hosts localhost`, a program that looks up a name, made in the same way.
    const LOOKUP: &str = include_str!("../outputs/network.strace.txt");
    /// The trace of one command of the build, `fmt --check`, that ended before one of its threads did.
    const ENDED: &str = include_str!("../outputs/ended-threads.strace.txt");
    const BINARY: &str = "ferr-aarch64-unknown-linux-gnu";
    /// How often a run starts `ferr`.
    const COMMANDS: usize = 18;
    const START: &str = "\"--version\"], 0xaaab0048b4c8 /* 5 vars */) = 0\n";

    /// What is wrong with the trace once the first `from` is `to`.
    fn changed(from: &str, to: &str) -> Vec<String> {
        assert!(TRACE.contains(from), "{from}");
        wrong(&TRACE.replacen(from, to, 1), BINARY, COMMANDS)
    }

    #[test]
    fn a_run_without_a_network_call_passes() {
        assert_eq!(wrong(TRACE, BINARY, COMMANDS), [""; 0]);
    }

    #[test]
    fn a_program_that_looks_up_a_name_is_refused() {
        let problems = wrong(LOOKUP, "getent", 1);
        assert_eq!(problems.len(), 4, "{problems:?}");
        assert!(problems[0].contains("the call socket: socket(AF_UNIX"));
        assert!(problems[1].contains("the call connect: connect(3, "));
    }

    #[test]
    fn a_run_with_a_network_call_is_refused() {
        for (call, line) in [
            (
                "socket",
                "socket(AF_INET, SOCK_STREAM|SOCK_CLOEXEC, IPPROTO_IP) = 3",
            ),
            (
                "connect",
                "connect(3, {sa_family=AF_INET}, 16 <unfinished ...>",
            ),
            ("connect", "<... connect resumed>) = 0"),
            ("io_uring_setup", "io_uring_setup(8, {flags=0}) = 3"),
            // What a trace says of a call that `strace` does not know.
            ("syscall_0x1c3", "syscall_0x1c3(0, 0, 0, 0, 0, 0) = 0"),
        ] {
            let problems = changed(START, &format!("{START}173   {line}\n"));
            assert_eq!(problems, [format!("it made the call {call}: {line}")]);
        }
    }

    #[test]
    fn a_trace_that_does_not_show_the_whole_run_is_refused() {
        for commands in [0, COMMANDS - 1, COMMANDS + 1] {
            assert_eq!(wrong(TRACE, BINARY, commands).len(), 1, "{commands}");
        }
        assert_eq!(wrong("", BINARY, COMMANDS).len(), 1);
        assert_eq!(wrong("", BINARY, 0).len(), 1);
        // The system did not start the build, so nothing of it was traced.
        let refused = START.replace("= 0", "= -1 EACCES (Permission denied)");
        let problems = changed(START, &refused);
        assert!(problems[0].contains("shows 17 starts"), "{problems:?}");
        let whole = TRACE.trim_end();
        let (cut, _) = whole.rsplit_once('\n').unwrap();
        let problems = wrong(cut, BINARY, COMMANDS);
        assert_eq!(problems, ["it does not show the end of process 163"]);
        for line in ["", "socket(AF_INET) = 3", "173   something"] {
            let problems = changed(START, &format!("{START}{line}\n"));
            assert_eq!(problems, [format!("{line:?} is not a line of a trace")]);
        }
    }

    /// The system gives the number of a process that ended to a later one.
    #[test]
    fn a_process_whose_number_is_used_again_has_to_end_again() {
        let end = "165   +++ exited with 0 +++\n";
        let again = "165   execve(\"/usr/bin/mkdir\", [\"mkdir\"], 0xffffd7e8 /* 5 vars */) = 0\n";
        assert_eq!(
            changed(end, &format!("{end}{again}")),
            ["it does not show the end of process 165"]
        );
        assert_eq!(changed(end, &format!("{end}{again}{end}")), [""; 0]);
        // One that was ended while it asked to become the build never was it, and the next process with
        // its number is another program.
        let asked = format!("173   execve(\"/x/{BINARY}\", [\"x\"], 0x1 <unfinished ...>\n");
        let killed = "173   +++ killed by SIGKILL +++\n";
        let trace = format!(
            "{asked}{killed}{}{}",
            again.replace("165", "173"),
            end.replace("165", "173")
        );
        assert_eq!(
            wrong(&trace, BINARY, 1),
            [format!("it shows 0 starts of {BINARY}, and the run has 1")]
        );
    }

    #[test]
    fn a_thread_that_ended_before_a_call_made_none() {
        let line = "???( <unfinished ...>";
        assert!(ENDED.contains(line));
        assert_eq!(wrong(ENDED, BINARY, 1), [""; 0]);
        let end = "181   +++ exited with 0 +++\n";
        assert_eq!(changed(end, &format!("181   {line}\n{end}")), [""; 0]);
        for after in [
            "<... ??? resumed>) = 3",
            "--- SIGCHLD {si_signo=SIGCHLD} ---",
        ] {
            let problems = changed(end, &format!("181   {line}\n181   {after}\n{end}"));
            assert!(problems[0].contains("does not name: "), "{problems:?}");
        }
        // Without the end of the process, nothing says that it did not go on.
        assert_eq!(changed(end, &format!("181   {line}\n")).len(), 1);
        assert_eq!(
            changed(end, &format!("181   ???(3, 0) = 3\n{end}")).len(),
            1
        );
    }

    #[test]
    fn a_start_on_two_lines_counts_by_its_answer() {
        let two = |answer: &str| {
            let two = format!(" <unfinished ...>\n173   <... execve resumed>) = {answer}\n");
            changed(START, &START.replace(") = 0\n", &two))
        };
        assert_eq!(two("0"), [""; 0]);
        assert_eq!(two("-1 EACCES (Permission denied)").len(), 1);
    }

    #[test]
    fn only_the_traces_that_the_jobs_made_are_taken() {
        let folder = Folder::new();
        let (mut outputs, mut runs) = (serde_json::Map::new(), BTreeMap::new());
        for target in targets() {
            folder.file(target, TRACE.replace(BINARY, &files::binary(target)));
            let line = output(target, folder.path()).unwrap();
            let (output, hash) = line.split_once('=').unwrap();
            outputs.insert(output.to_owned(), json!(hash));
            let kept: Kept = (0..COMMANDS)
                .flat_map(|name| [format!("{name}.code"), format!("{name}.out")])
                .map(|name| (name, Vec::new()))
                .collect();
            runs.insert(target.to_owned(), kept);
        }
        assert_eq!(outputs.len(), 4);
        let checked = |outputs: &serde_json::Map<_, _>, runs: &BTreeMap<_, _>| {
            let outputs = serde_json::Value::Object(outputs.clone()).to_string();
            check(folder.path(), &outputs, runs)
        };
        assert_eq!(checked(&outputs, &runs), Ok(vec![]));
        for target in targets() {
            let mut without = outputs.clone();
            without.remove(&format!("trace-{target}"));
            let error = checked(&without, &runs).unwrap_err();
            assert!(error.contains("no job gave the hash"), "{error}");
            let mut fewer = runs.clone();
            fewer.remove(target);
            assert!(checked(&outputs, &fewer).unwrap_err().contains("no run"));
            runs.get_mut(target).unwrap().remove("0.code");
            let problems = checked(&outputs, &runs).unwrap();
            assert_eq!(problems.len(), 1);
            assert!(problems[0].starts_with(target), "{problems:?}");
            runs.get_mut(target)
                .unwrap()
                .insert("0.code".into(), vec![]);
        }
        folder.file("x86_64-unknown-linux-gnu", LOOKUP);
        let error = checked(&outputs, &runs).unwrap_err();
        assert!(
            error.contains("is not the file that its job made"),
            "{error}"
        );
        assert!(output("aarch64-apple-darwin", folder.path()).is_err());
    }
}
