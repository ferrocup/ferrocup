//! What a build needs of the system it runs on: a part of the Check stage.
//!
//! A program of the runner's prints what a build holds, and this module reads that. Output that is not
//! understood is refused, so that a program that changes its form can't make a check pass.

use std::path::Path;
use std::process::Command;

use crate::files;

/// The newest version of glibc that a build may ask for, which is the one of the oldest systems that it
/// runs on.
const GLIBC: [u32; 2] = [2, 28];
/// The libraries that a glibc build may need: glibc's own, its loaders, and the unwinder.
const LIBRARIES: [&str; 9] = [
    "ld-linux-aarch64.so.1",
    "ld-linux-x86-64.so.2",
    "libc.so.6",
    "libdl.so.2",
    "libgcc_s.so.1",
    "libm.so.6",
    "libpthread.so.0",
    "librt.so.1",
    "libutil.so.1",
];
/// The loader that starts each glibc build. The VS Code extension takes a glibc build only on a system
/// that has started it with the same one.
const LOADERS: [(&str, &str); 2] = [
    ("aarch64-unknown-linux-gnu", "/lib/ld-linux-aarch64.so.1"),
    ("x86_64-unknown-linux-gnu", "/lib64/ld-linux-x86-64.so.2"),
];

/// The entries of the dynamic section that no glibc build may have. The first two are folders in which
/// libraries are looked for before those of the system, and the others name more libraries to load.
const REFUSED_ENTRIES: [&str; 6] = [
    "RPATH",
    "RUNPATH",
    "AUDIT",
    "DEPAUDIT",
    "AUXILIARY",
    "FILTER",
];

/// The libraries that a macOS build may need, by their whole paths: a library of the same name in another
/// folder is another one. This one is part of every macOS.
const MACOS_LIBRARIES: [&str; 1] = ["/usr/lib/libSystem.B.dylib"];
/// The DLLs that a Windows build may import, which every Windows it is for has. Rust's standard library
/// takes functions from each of them, and `ferr` has no use for the others that it names. The builds of
/// 0.0.1 import all four and nothing else.
const DLLS: [&str; 4] = [
    "api-ms-win-core-synch-l1-2-0.dll",
    "bcryptprimitives.dll",
    "kernel32.dll",
    "ntdll.dll",
];
/// What the names of the DLLs of Microsoft's C runtime, and of what is installed with it, start with.
const C_RUNTIME: [&str; 8] = [
    "api-ms-win-crt-",
    "concrt",
    "msvcp",
    "msvcr",
    "ucrtbase",
    "vccorlib",
    "vcomp",
    "vcruntime",
];
/// The functions that open a connection, talk over one, look up a name or run a command on another
/// machine, in glibc, macOS and Windows. `ferr` never uses the network, so it has no use for any of
/// them. The list can't be complete. On Linux the traced runs show what it misses.
const NETWORK: [&str; 105] = [
    "CFHostStartInfoResolution",
    "CFReadStreamCreateForHTTPRequest",
    "CFSocketCreate",
    "CFSocketCreateWithNative",
    "CFStreamCreatePairWithSocketToCFHost",
    "CFStreamCreatePairWithSocketToHost",
    "DNSServiceBrowse",
    "DNSServiceGetAddrInfo",
    "DNSServiceQueryRecord",
    "DNSServiceRegister",
    "DNSServiceResolve",
    "DnsQueryEx",
    "DnsQuery_A",
    "DnsQuery_UTF8",
    "DnsQuery_W",
    "GetAddrInfoExA",
    "GetAddrInfoExW",
    "GetAddrInfoW",
    "GetNameInfoW",
    "InternetOpenA",
    "InternetOpenW",
    // Every class of macOS, such as `NSURLSession`. `ferr` uses none.
    "OBJC_CLASS_",
    "WSAAccept",
    "WSAConnect",
    "WSAConnectByList",
    "WSAConnectByNameA",
    "WSAConnectByNameW",
    "WSAIoctl",
    "WSARecv",
    "WSARecvFrom",
    "WSASend",
    "WSASendTo",
    "WSASocketA",
    "WSASocketW",
    "WSAStartup",
    "WinHttpOpen",
    // Other names that glibc has for some of the functions below.
    "__connect",
    "__recv",
    "__recv_chk",
    "__recvfrom_chk",
    "__res_nquery",
    "__res_nsearch",
    "__res_query",
    "__res_search",
    "__send",
    "__socket",
    "accept",
    "accept4",
    "bind",
    "connect",
    "connectx",
    "getaddrinfo",
    "getaddrinfo_a",
    "getaddrinfo_async_start",
    "gethostbyaddr",
    "gethostbyaddr_r",
    "gethostbyname",
    "gethostbyname2",
    "gethostbyname2_r",
    "gethostbyname_r",
    "gethostent",
    "gethostent_r",
    "getipnodebyaddr",
    "getipnodebyname",
    "getnameinfo",
    "getnetbyaddr",
    "getnetbyaddr_r",
    "getnetbyname",
    "getnetbyname_r",
    "getnetent",
    "getnetent_r",
    "iruserok",
    "iruserok_af",
    "iruserok_sa",
    "listen",
    "nw_connection_create",
    "nw_listener_create",
    "rcmd",
    "rcmd_af",
    "recv",
    "recvfrom",
    "recvmmsg",
    "recvmsg",
    "recvmsg_x",
    "res_9_nquery",
    "res_9_nsearch",
    "res_9_query",
    "res_9_search",
    "res_nquery",
    "res_nsearch",
    "res_query",
    "res_search",
    "rexec",
    "rexec_af",
    "rresvport",
    "rresvport_af",
    "ruserok",
    "ruserok_af",
    "send",
    "sendmmsg",
    "sendmsg",
    "sendmsg_x",
    "sendto",
    "socket",
    "socketpair",
];

/// Checks the builds for `targets` in `folder`, each of which has to be the one that its job made.
/// `outputs` is the outputs of those jobs, as a JSON object. It gives everything that is wrong.
pub(crate) fn check(folder: &Path, targets: &[&str], outputs: &str) -> Result<Vec<String>, String> {
    let mut problems = Vec::new();
    for target in targets {
        let build = files::build(target, folder, outputs)?;
        let found = found(target, |program, options| printed(program, options, &build))?;
        problems.extend(
            found
                .into_iter()
                .map(|problem| format!("{target}: {problem}")),
        );
    }
    Ok(problems)
}

/// What is wrong with the build for `target`. `ask` gives what a program prints about it.
fn found(
    target: &str,
    ask: impl Fn(&str, &[&str]) -> Result<String, String>,
) -> Result<Vec<String>, String> {
    let found = if let Some(loader) = loader(target) {
        let options = [
            "--wide",
            "--program-headers",
            "--dynamic",
            "--version-info",
            "--dyn-syms",
        ];
        let printed = ask("readelf", &options)?;
        let mut found = of_glibc(loader, &printed);
        found.extend(network(&imports_of_glibc(&printed)));
        found
    } else if target.ends_with("-apple-darwin") {
        let mut found = of_macos(&ask("otool", &["-arch", "all", "-L"])?);
        found.extend(network(&imports_of_macos(&ask("nm", &["-u"])?)));
        // An x86-64 system runs a program that has no signature.
        if target.starts_with("aarch64-") {
            let options = ["--display", "--verbose=4"];
            found.extend(ad_hoc(&ask("codesign", &options)?));
        }
        found
    } else if target.ends_with("-windows-msvc") {
        let printed = ask("llvm-readobj", &["--coff-imports"])?;
        let mut found = dlls(&printed);
        found.extend(network(&imports_of_windows(&printed)));
        found
    } else {
        // A musl build imports nothing.
        return Err(format!("there is no check of the build for {target}"));
    };
    Ok(found)
}

/// The loader that the build for `target` has to name, if it is a glibc build.
fn loader(target: &str) -> Option<&'static str> {
    let (_, loader) = LOADERS.iter().find(|(name, _)| *name == target)?;
    Some(loader)
}

/// What `program` prints about a build. `codesign` prints it on standard error.
fn printed(program: &str, options: &[&str], build: &Path) -> Result<String, String> {
    let output = Command::new(program)
        .args(options)
        .arg(build)
        // The words that are searched for are the English ones.
        .env("LC_ALL", "C")
        .output()
        .map_err(|error| format!("cannot run {program}: {error}"))?;
    if output.status.success() {
        let printed = if program == "codesign" {
            output.stderr
        } else {
            output.stdout
        };
        String::from_utf8(printed).map_err(|_| {
            format!(
                "what {program} printed for {} is not UTF-8",
                build.display()
            )
        })
    } else {
        Err(format!(
            "{program} failed for {}: {}",
            build.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// What is wrong with a glibc build, by what `readelf` printed. The build has to name `loader`.
fn of_glibc(loader: &str, printed: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let loaders: Vec<&str> = between(printed, "[Requesting program interpreter: ", "]").collect();
    if loaders != [loader] {
        problems.push(format!(
            "it asks to be started by {loaders:?}, and not by {loader}"
        ));
    }
    let mut libraries = between(printed, "Shared library: [", "]").peekable();
    if libraries.peek().is_none() {
        problems.push("readelf named no library that it needs".to_owned());
    }
    for library in libraries.filter(|library| !LIBRARIES.contains(library)) {
        problems.push(format!(
            "it needs {library}, which is not on the list of what a build may need"
        ));
    }
    // Every entry has its name in brackets, before its value.
    for entry in between(printed, " (", ")").filter(|entry| REFUSED_ENTRIES.contains(entry)) {
        problems.push(format!(
            "it has the entry {entry}, which changes what the loader loads"
        ));
    }
    let mut versions: Vec<&str> = between(printed, " Name: GLIBC_", " ").collect();
    versions.sort_unstable();
    versions.dedup();
    if versions.is_empty() {
        problems.push("readelf named no version of glibc that it needs".to_owned());
    }
    for version in versions {
        let numbers: Result<Vec<u32>, _> = version.split('.').map(str::parse).collect();
        if numbers.map_or(true, |numbers| numbers > GLIBC.to_vec()) {
            let [major, minor] = GLIBC;
            problems.push(format!(
                "it needs GLIBC_{version}, and has to run with glibc {major}.{minor}"
            ));
        }
    }
    problems
}

/// What is wrong with the libraries that a macOS build needs, by what `otool -L` printed: the path of the
/// build, and then a line for each library, which starts with a tab. After the path of a library are its
/// versions in brackets. A file with builds for more than one CPU has a line without a tab for each, and
/// no build of a release is one.
fn of_macos(printed: &str) -> Vec<String> {
    let libraries: Vec<&str> = printed.lines().skip(1).collect();
    if libraries.is_empty() {
        return vec!["otool named no library that it needs".to_owned()];
    }
    libraries
        .into_iter()
        .filter_map(|line| {
            let Some(library) = line.strip_prefix('\t') else {
                return Some(format!("otool printed {line:?}, which names no library"));
            };
            let library = library
                .split_once(" (compatibility version ")
                .map_or(library, |(library, _)| library);
            (!MACOS_LIBRARIES.contains(&library)).then(|| {
                format!("it needs {library}, which is not on the list of what a build may need")
            })
        })
        .collect()
}

/// What is wrong with the DLLs that a Windows build imports, by what `llvm-readobj` printed. It names
/// one in each block of imports, also for a DLL whose loading is delayed.
fn dlls(printed: &str) -> Vec<String> {
    let lines = || printed.lines().map(str::trim);
    let names: Vec<&str> = lines()
        .filter_map(|line| line.strip_prefix("Name:"))
        .map(str::trim)
        .collect();
    let mut problems = Vec::new();
    if names.is_empty() {
        problems.push("llvm-readobj named no DLL that it imports".to_owned());
    }
    // A block whose DLL was not found would hide what it imports.
    let blocks = lines().filter(|line| line.ends_with("Import {")).count();
    if blocks != names.len() {
        problems.push(format!(
            "llvm-readobj named {} DLLs in {blocks} blocks of imports",
            names.len()
        ));
    }
    for name in names {
        // Windows does not tell capital letters from small ones in the name of a file.
        let small = name.to_ascii_lowercase();
        if C_RUNTIME.iter().any(|start| small.starts_with(start)) {
            problems.push(format!(
                "it imports {name} of the C runtime, which `crt-static` has to link into it"
            ));
        } else if !DLLS.contains(&small.as_str()) {
            problems.push(format!(
                "it imports {name}, which is not on the list of what a build may import"
            ));
        }
    }
    problems
}

/// What is wrong with the signature of a macOS build, by what `codesign` printed. The linker gives a
/// build an ad hoc one, and macOS on ARM64 runs no program without one. A signature of another kind is
/// one that no step of a release makes.
fn ad_hoc(printed: &str) -> Vec<String> {
    let is_ad_hoc = printed.lines().any(|line| line == "Signature=adhoc");
    let flags = between(printed, "CodeDirectory ", ")")
        .find_map(|line| line.split_once(" flags=")?.1.split_once('('));
    if is_ad_hoc && flags.is_some_and(|(_, flags)| flags == "adhoc,linker-signed") {
        Vec::new()
    } else {
        vec!["it does not have the ad hoc signature that the linker gives".to_owned()]
    }
}

/// What is wrong with the names of the functions that a build imports.
fn network(imports: &[&str]) -> Vec<String> {
    // Each of these builds imports some, so without any the output was not understood.
    if imports.is_empty() {
        return vec!["no function that it imports was found".to_owned()];
    }
    imports
        .iter()
        .filter_map(|name| match *name {
            "" => Some("it imports a function by its number, which does not say what it is".into()),
            name if name.contains(char::is_whitespace) => Some(format!(
                "it imports {name:?}, which is not the name of a function"
            )),
            name if NETWORK.contains(&name) => {
                Some(format!("it imports {name}, which uses the network"))
            }
            _ => None,
        })
        .collect()
}

/// The functions that a glibc build imports, by the symbols that `readelf` printed. After the name is
/// the version of it, as in `read@GLIBC_2.17`.
fn imports_of_glibc(printed: &str) -> Vec<&str> {
    printed
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            words.next()?.strip_suffix(':')?.parse::<u32>().ok()?;
            // The section that has the symbol, which is none, and then the name.
            words.find(|word| *word == "UND")?;
            words.next()?.split('@').next()
        })
        .collect()
}

/// The functions that a macOS build imports, by what `nm -u` printed: a name on each line, with a `_` in
/// front, and on x86-64 sometimes with a variant behind it, as in `_close$NOCANCEL`. A line of another
/// form is given whole.
fn imports_of_macos(printed: &str) -> Vec<&str> {
    printed
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .filter_map(|line| line.strip_prefix('_').unwrap_or(line).split('$').next())
        .collect()
}

/// The functions that a Windows build imports, by what `llvm-readobj` printed. After the name is a number
/// in brackets. A function that is imported by its number alone has an empty name.
fn imports_of_windows(printed: &str) -> Vec<&str> {
    printed
        .lines()
        .filter_map(|line| line.trim().strip_prefix("Symbol:"))
        .map(|name| name.rsplit_once('(').map_or(name, |(name, _)| name).trim())
        .collect()
}

/// What each line of `text` has between `start` and the next `end`, or the end of the line.
fn between<'a>(text: &'a str, start: &'a str, end: &'a str) -> impl Iterator<Item = &'a str> {
    text.lines()
        .filter_map(move |line| line.split_once(start)?.1.split(end).next())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::testing::Folder;

    /// What was printed for a real build of each target, in the form of GNU `readelf`. It is LLVM's
    /// program of that name that wrote it, so a run of GNU's own has still to confirm the form.
    const PRINTED: [&str; 2] = [
        include_str!("../outputs/aarch64-unknown-linux-gnu.txt"),
        include_str!("../outputs/x86_64-unknown-linux-gnu.txt"),
    ];

    /// What `nm` printed for a real build of each target.
    const MACOS: [&str; 2] = [
        include_str!("../outputs/aarch64-apple-darwin.txt"),
        include_str!("../outputs/x86_64-apple-darwin.txt"),
    ];
    /// What `otool` printed for a real build of each target, but for the folder that the build was in.
    const NEEDED: [&str; 2] = [
        include_str!("../outputs/aarch64-apple-darwin.otool.txt"),
        include_str!("../outputs/x86_64-apple-darwin.otool.txt"),
    ];
    /// What `codesign` printed for a real build, but for the folder that the build was in.
    const SIGNATURE: &str = include_str!("../outputs/aarch64-apple-darwin.codesign.txt");
    /// What `llvm-readobj` printed for the build of 0.0.1 for each target.
    const IMPORTED: [&str; 2] = [
        include_str!("../outputs/aarch64-pc-windows-msvc.txt"),
        include_str!("../outputs/x86_64-pc-windows-msvc.txt"),
    ];
    /// Written by hand in the same form, with one DLL. No program that imports a function by its number
    /// has been read yet.
    const WINDOWS: &str = "
File: ferr-x86_64-pc-windows-msvc.exe
Format: COFF-x86-64
Arch: x86_64
AddressSize: 64bit
Import {
  Name: KERNEL32.dll
  ImportLookupTableRVA: 0x2C094
  ImportAddressTableRVA: 0x2C404
  Symbol: CloseHandle (141)
  Symbol: ReadFile (1172)
}
";

    /// What is wrong with the first build once `from` is `to` in what was printed for it.
    fn changed(from: &str, to: &str) -> Vec<String> {
        assert!(PRINTED[0].contains(from), "{from}");
        of_glibc(LOADERS[0].1, &PRINTED[0].replace(from, to))
    }

    #[test]
    fn a_build_for_glibc_2_28_passes() {
        for ((_, loader), printed) in LOADERS.iter().zip(PRINTED) {
            assert_eq!(of_glibc(loader, printed), [""; 0]);
        }
    }

    #[test]
    fn a_newer_glibc_is_refused() {
        for version in [
            "2.28.1",
            "2.29",
            "2.100",
            "3.0",
            "PRIVATE",
            "ABI_DT_RELR",
            "",
        ] {
            assert_eq!(
                changed("Name: GLIBC_2.18 ", &format!("Name: GLIBC_{version} ")),
                [format!(
                    "it needs GLIBC_{version}, and has to run with glibc 2.28"
                )]
            );
        }
        for version in ["2.2.5", "2.3", "2.28", "1.99"] {
            let problems = changed("Name: GLIBC_2.18 ", &format!("Name: GLIBC_{version} "));
            assert_eq!(problems, [""; 0], "{version}");
        }
    }

    #[test]
    fn a_library_outside_the_list_is_refused() {
        for library in ["libssl.so.3", "libc.musl-aarch64.so.1", "libc.so", ""] {
            assert_eq!(
                changed("[libdl.so.2]", &format!("[{library}]")),
                [format!(
                    "it needs {library}, which is not on the list of what a build may need"
                )]
            );
        }
    }

    #[test]
    fn an_entry_that_changes_what_is_loaded_is_refused() {
        for (tag, entry) in [
            (
                "RUNPATH",
                "0x000000000000001d (RUNPATH)            Library runpath: [/home/runner/evil:$ORIGIN]",
            ),
            (
                "RPATH",
                "0x000000000000000f (RPATH)              Library rpath: [/tmp/evil]",
            ),
            (
                "AUDIT",
                "0x000000006ffffefc (AUDIT)              Audit library: [evil.so]",
            ),
            (
                "DEPAUDIT",
                "0x000000006ffffefb (DEPAUDIT)           Dependency audit library: [evil.so]",
            ),
            (
                "FILTER",
                "0x000000007fffffff (FILTER)             Filter library: [evil.so]",
            ),
            (
                "AUXILIARY",
                "0x000000007ffffffd (AUXILIARY)          Auxiliary library: [evil.so]",
            ),
        ] {
            for ((_, loader), printed) in LOADERS.iter().zip(PRINTED) {
                let needed = "  0x0000000000000001 (NEEDED) ";
                assert!(printed.contains(needed));
                let printed = printed.replacen(needed, &format!("  {entry}\n{needed}"), 1);
                assert_eq!(
                    of_glibc(loader, &printed),
                    [format!(
                        "it has the entry {tag}, which changes what the loader loads"
                    )]
                );
            }
        }
    }

    #[test]
    fn another_loader_is_refused() {
        for (from, to) in [
            (LOADERS[0].1, LOADERS[1].1),
            (LOADERS[0].1, "/lib/ld-musl-aarch64.so.1"),
            ("Requesting program interpreter", ""),
        ] {
            let problems = changed(from, to);
            assert_eq!(problems.len(), 1, "{problems:?}");
            assert!(problems[0].starts_with("it asks to be started by "));
        }
    }

    #[test]
    fn output_of_another_kind_is_refused() {
        for (from, problem) in [
            (
                "(NEEDED)       Shared library",
                "readelf named no library that it needs",
            ),
            (
                " Name: GLIBC_",
                "readelf named no version of glibc that it needs",
            ),
        ] {
            assert_eq!(changed(from, ""), [problem]);
        }
        assert_eq!(of_glibc(LOADERS[0].1, "").len(), 3);
    }

    #[test]
    fn a_build_that_imports_the_network_is_refused() {
        type Imports = fn(&str) -> Vec<&str>;
        let outputs: [(&str, Imports, [&str; 3]); 5] = [
            (PRINTED[0], imports_of_glibc, [" ", "getcwd", "@"]),
            (PRINTED[1], imports_of_glibc, [" ", "getcwd", "@"]),
            (MACOS[0], imports_of_macos, ["\n_", "getcwd", "\n"]),
            (MACOS[1], imports_of_macos, ["\n_", "close", "$"]),
            (WINDOWS, imports_of_windows, [": ", "ReadFile", " "]),
        ];
        for (printed, imports, [before, name, after]) in outputs {
            assert_eq!(network(&imports(printed)), [""; 0]);
            let with = |function: &str| {
                let changed = printed.replace(
                    &format!("{before}{name}{after}"),
                    &format!("{before}{function}{after}"),
                );
                network(&imports(&changed))
            };
            for function in NETWORK {
                assert_eq!(
                    with(function),
                    [format!("it imports {function}, which uses the network")]
                );
            }
            // A longer name that ends with one of them.
            assert_eq!(with("disconnect"), [""; 0]);
        }
        let by_number = WINDOWS.replace("ReadFile", "");
        assert_eq!(
            network(&imports_of_windows(&by_number)),
            ["it imports a function by its number, which does not say what it is"]
        );
    }

    #[test]
    fn every_import_is_read() {
        assert_eq!(imports_of_glibc(PRINTED[0]).len(), 90);
        assert_eq!(imports_of_glibc(PRINTED[1]).len(), 90);
        assert_eq!(imports_of_macos(MACOS[0]).len(), 93);
        assert_eq!(imports_of_macos(MACOS[1]).len(), 93);
        assert_eq!(imports_of_windows(WINDOWS), ["CloseHandle", "ReadFile"]);
        for printed in IMPORTED {
            assert_eq!(imports_of_windows(printed).len(), 106);
        }
        // A form of `nm` that is not the one it has today.
        for line in ["U _socket", "_socket (from libSystem)"] {
            assert_eq!(
                network(&imports_of_macos(line)),
                [format!(
                    "it imports {:?}, which is not the name of a function",
                    line.trim_start_matches('_')
                )]
            );
        }
        assert_eq!(network(&imports_of_macos("\n")).len(), 1);
        for imports in [imports_of_glibc, imports_of_windows] {
            assert_eq!(
                network(&imports("nothing of the kind\n")),
                ["no function that it imports was found"]
            );
        }
    }

    #[test]
    fn a_build_without_the_ad_hoc_signature_is_refused() {
        assert_eq!(ad_hoc(SIGNATURE), [""; 0]);
        for (from, to) in [
            ("Signature=adhoc\n", ""),
            ("Signature=adhoc\n", "Signature size=9012\n"),
            // What signing it again gives.
            ("0x20002(adhoc,linker-signed)", "0x2(adhoc)"),
            ("0x20002(adhoc,linker-signed)", "0x10000(runtime)"),
            ("CodeDirectory ", ""),
        ] {
            assert!(SIGNATURE.contains(from), "{from}");
            assert_eq!(
                ad_hoc(&SIGNATURE.replace(from, to)),
                ["it does not have the ad hoc signature that the linker gives"]
            );
        }
        assert_eq!(ad_hoc("").len(), 1);
    }

    #[test]
    fn a_macos_library_outside_the_list_is_refused() {
        const LIBRARY: &str = MACOS_LIBRARIES[0];
        for printed in NEEDED {
            assert_eq!(of_macos(printed), [""; 0]);
            for library in [
                "/opt/homebrew/opt/zstd/lib/libzstd.1.dylib",
                "/usr/local/lib/libSystem.B.dylib",
                "@rpath/libSystem.B.dylib",
                "libSystem.B.dylib",
                "/usr/lib/libSystem.B.dylib.old",
                "/System/Library/Frameworks/Network.framework/Versions/A/Network",
                "",
            ] {
                let problems = [format!(
                    "it needs {library}, which is not on the list of what a build may need"
                )];
                assert_eq!(of_macos(&printed.replace(LIBRARY, library)), problems);
                // One more, after the one that is allowed.
                let more = format!(
                    "{printed}\t{library} (compatibility version 1.0.0, current version 1.0.0, weak)\n"
                );
                assert_eq!(of_macos(&more), problems);
            }
            // Without the versions, or in another form.
            let changed = printed.replace(" (compatibility version", " (version");
            assert_eq!(of_macos(&changed).len(), 1);
            let without_tab = of_macos(&printed.replace('\t', ""));
            assert_eq!(without_tab.len(), 1);
            assert!(without_tab[0].contains("which names no library"));
            // The path of the build alone.
            let path = printed.lines().next().unwrap();
            assert_eq!(of_macos(path), ["otool named no library that it needs"]);
        }
        assert_eq!(of_macos("").len(), 1);
    }

    #[test]
    fn a_dll_outside_the_list_is_refused() {
        assert_eq!(dlls(WINDOWS), [""; 0]);
        for printed in IMPORTED {
            assert_eq!(dlls(printed), [""; 0]);
        }
        for name in DLLS {
            for name in [name.to_owned(), name.to_ascii_uppercase()] {
                assert_eq!(dlls(&WINDOWS.replace("KERNEL32.dll", &name)), [""; 0]);
            }
        }
        for name in [
            "USER32.dll",
            "WS2_32.dll",
            "kernel32",
            "my.kernel32.dll",
            "",
        ] {
            assert_eq!(
                dlls(&WINDOWS.replace("KERNEL32.dll", name)),
                [format!(
                    "it imports {name}, which is not on the list of what a build may import"
                )]
            );
        }
    }

    #[test]
    fn a_c_runtime_that_is_not_linked_in_is_refused() {
        for name in [
            "VCRUNTIME140.dll",
            "vcruntime140_1.dll",
            "vcruntime140d.dll",
            "ucrtbase.dll",
            "ucrtbased.dll",
            "api-ms-win-crt-runtime-l1-1-0.dll",
            "MSVCP140.dll",
            "msvcp140_1.dll",
            "msvcrt.dll",
            "concrt140.dll",
        ] {
            let printed = WINDOWS.replace("KERNEL32.dll", name);
            // One that is loaded only when it is first used is refused too.
            for printed in [printed.replace("Import {", "DelayImport {"), printed] {
                assert_eq!(
                    dlls(&printed),
                    [format!(
                        "it imports {name} of the C runtime, which `crt-static` has to link into it"
                    )]
                );
            }
        }
    }

    #[test]
    fn a_block_of_imports_that_names_no_dll_is_refused() {
        assert_eq!(dlls("").len(), 1);
        let nameless = format!("{WINDOWS}Import {{\n  Symbol: ReadFile (1172)\n}}\n");
        assert_eq!(
            dlls(&nameless),
            ["llvm-readobj named 1 DLLs in 2 blocks of imports"]
        );
    }

    #[test]
    fn the_extension_expects_the_same_loaders() {
        let extension = include_str!("../../../../editors/vscode/src/target.ts");
        for (target, loader) in LOADERS {
            assert!(
                extension.contains(&format!("\"{target}\": \"{loader}\"")),
                "{target}"
            );
        }
        assert_eq!(extension.matches("/ld-").count(), LOADERS.len());
    }

    #[test]
    fn a_program_that_fails_is_a_failure_whatever_it_printed() {
        let build = Path::new("a-build");
        // Cargo is there wherever this test runs. It prints its help and ends well, or refuses the option.
        let cargo = env!("CARGO");
        let error = printed(cargo, &["--no-such-option"], build).unwrap_err();
        assert!(error.contains("failed for a-build: "), "{error}");
        assert!(
            printed(cargo, &["--help"], build)
                .unwrap()
                .contains("Usage")
        );
    }

    /// Each check is made for the targets that it is for.
    #[test]
    fn every_check_is_made() {
        /// What each program prints, and then what is changed in it.
        type Pairs<'a> = &'a [(&'a str, &'a str)];
        let [arm64, x64] = PRINTED;
        let cases: &[(&str, Pairs, Pairs)] = &[
            (
                LOADERS[0].0,
                &[("readelf", arm64)],
                &[("_2.28 ", "_2.29 "), (" read@", " send@")],
            ),
            (
                LOADERS[1].0,
                &[("readelf", x64)],
                &[("_2.28 ", "_2.29 "), (" read@", " send@")],
            ),
            (
                "aarch64-apple-darwin",
                &[
                    ("otool", NEEDED[0]),
                    ("nm", MACOS[0]),
                    ("codesign", SIGNATURE),
                ],
                &[
                    ("_read\n", "_send\n"),
                    (",linker-signed", ""),
                    ("libSystem", "libcurl"),
                ],
            ),
            (
                "x86_64-apple-darwin",
                &[("otool", NEEDED[1]), ("nm", MACOS[1])],
                &[("_getenv\n", "_send\n"), ("libSystem", "libcurl")],
            ),
            (
                "aarch64-pc-windows-msvc",
                &[("llvm-readobj", IMPORTED[0])],
                &[("ProcessPrng", "send"), ("KERNEL32", "ucrtbase")],
            ),
            (
                "x86_64-pc-windows-msvc",
                &[("llvm-readobj", IMPORTED[1])],
                &[("ProcessPrng", "send"), ("KERNEL32", "ucrtbase")],
            ),
        ];
        for (target, outputs, changes) in cases {
            for (from, to) in [("", "")].iter().chain(*changes) {
                let problems = found(target, |program, options| {
                    // Without it, `otool` reads one of several builds in a file.
                    let every = options.windows(2).any(|pair| pair == ["-arch", "all"]);
                    assert_eq!(every, program == "otool");
                    let output = outputs.iter().find(|(name, _)| *name == program);
                    Ok(output.unwrap().1.replace(from, to))
                });
                let is_wrong = !from.is_empty();
                assert_eq!(!problems.unwrap().is_empty(), is_wrong, "{target}: {to}");
            }
        }
    }

    #[test]
    fn only_the_build_that_its_job_made_is_checked() {
        let folder = Folder::new();
        let mut outputs = serde_json::Map::new();
        for (output, name) in files::of_builds() {
            folder.file(&name, &name);
            outputs.insert(output, json!(files::sha256(name.as_bytes())));
        }
        let check = |target| {
            let outputs = serde_json::Value::Object(outputs.clone()).to_string();
            check(folder.path(), &[target], &outputs).unwrap_err()
        };
        let [(target, _), _] = LOADERS;
        folder.file(&files::binary(target), "another");
        assert!(check(target).contains("is not the file that its job made"));
        assert!(check("aarch64-unknown-linux-musl").contains("there is no check"));
        assert!(check("another").contains("is not a target"));
    }
}
