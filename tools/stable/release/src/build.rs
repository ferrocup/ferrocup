//! One build of `ferr`: the Build stage.
//!
//! Every target is built by the same command, on a machine of its own system.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::files::{self, TARGETS};

/// Builds `ferr` for `target`, and writes it into `folder` under the name that a release gives it.
/// `variables` is the name of every variable of the environment. It gives the line that makes the hash
/// of the build an output of a job.
pub(crate) fn build(
    target: &str,
    root: &Path,
    folder: &Path,
    variables: impl IntoIterator<Item = OsString>,
) -> Result<String, String> {
    if !TARGETS.contains(&target) {
        return Err(format!("{target:?} is not a target of a release"));
    }
    if let Some(name) = in_the_way(variables) {
        return Err(format!(
            "the variable {name} is set, which can change what is built"
        ));
    }
    let host = output(
        Command::new("rustc")
            .args(["--print", "host-tuple"])
            .current_dir(root),
    )?;
    right_host(target, host.trim())?;
    let built = root.join("target");
    // Cargo reads `.cargo/config.toml` from the folder it runs in, and from the ones above it.
    let mut cargo = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    cargo
        .args([
            "build",
            "--locked",
            "--release",
            "--package",
            "ferrocup_cli",
        ])
        .args(["--target", target, "--target-dir"])
        .arg(&built)
        .current_dir(root);
    output(&mut cargo)?;
    let made = built.join(target).join("release");
    let made = made.join(format!("ferr{}", files::exe(target)));
    let (name, bytes) = (files::binary(target), files::read(&made)?);
    fs::create_dir_all(folder)
        .and_then(|()| fs::write(folder.join(&name), &bytes))
        .map_err(|error| format!("cannot write {name}: {error}"))?;
    Ok(format!("sha256-{target}={}", files::sha256(&bytes)))
}

/// Runs a program, and gives what it writes to standard output. What it writes to standard error is
/// shown.
fn output(command: &mut Command) -> Result<String, String> {
    let shown = command.get_program().to_string_lossy().into_owned();
    let output = command
        .stderr(Stdio::inherit())
        .output()
        .map_err(|error| format!("cannot run {shown}: {error}"))?;
    if !output.status.success() {
        return Err(format!("{shown} failed: {}", output.status));
    }
    String::from_utf8(output.stdout).map_err(|_| format!("{shown} printed no UTF-8 text"))
}

/// The variables that are refused by their whole names. The first two replace the flags in
/// `.cargo/config.toml`, which link the C runtime into the builds for Windows. The last five are read by
/// the linkers, or say which macOS a build is for. GNU's linker makes a run path of `LD_RUN_PATH`.
const REFUSED: [&str; 8] = [
    "RUSTFLAGS",
    "CARGO_ENCODED_RUSTFLAGS",
    "CARGO_INCREMENTAL",
    "MACOSX_DEPLOYMENT_TARGET",
    "SDKROOT",
    "LINK",
    "_LINK_",
    "LD_RUN_PATH",
];

/// The first variable that is known to change how Cargo, the compiler or the linker builds, even an
/// empty one. The list can't be complete.
fn in_the_way(variables: impl IntoIterator<Item = OsString>) -> Option<String> {
    variables
        .into_iter()
        .map(|name| name.to_string_lossy().into_owned())
        .find(|name| {
            // Windows does not tell capital letters from small ones here.
            let name = name.to_ascii_uppercase();
            REFUSED.contains(&name.as_str())
                || (name.starts_with("CARGO_BUILD_") && name != "CARGO_BUILD_WARNINGS")
                || [
                    "CARGO_PROFILE_",
                    "CARGO_TARGET_",
                    "CARGO_UNSTABLE_",
                    "RUSTC",
                ]
                .iter()
                .any(|start| name.starts_with(start))
        })
}

/// Asks that the compiler is one of the target's own system and CPU, with two exceptions. A build for
/// musl is made on the glibc system of the same CPU. Both builds for macOS are made on ARM64, because
/// GitHub's x86-64 runner for macOS can be far slower.
fn right_host(target: &str, host: &str) -> Result<(), String> {
    let right = match target {
        "x86_64-apple-darwin" => "aarch64-apple-darwin".to_owned(),
        _ => target.replace("-linux-musl", "-linux-gnu"),
    };
    if host == right {
        Ok(())
    } else {
        Err(format!(
            "{target} is built by the compiler of {right}, and this one is of {host}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    fn in_the_way(names: &[&str]) -> Option<String> {
        super::in_the_way(names.iter().map(OsString::from))
    }

    #[test]
    fn a_variable_that_changes_the_build_is_refused() {
        for name in [
            "RUSTFLAGS",
            "CARGO_ENCODED_RUSTFLAGS",
            "rustflags",
            "CARGO_BUILD_RUSTFLAGS",
            "CARGO_BUILD_TARGET",
            "CARGO_PROFILE_RELEASE_DEBUG",
            "CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS",
            "RUSTC_WRAPPER",
            "RUSTC",
            "CARGO_INCREMENTAL",
            "MACOSX_DEPLOYMENT_TARGET",
            "_LINK_",
            "LD_RUN_PATH",
        ] {
            assert_eq!(in_the_way(&["PATH", name]), Some(name.to_owned()));
        }
        // What `cargo run` sets for the tool, and the settings of the checks.
        let fine = [
            "CARGO",
            "CARGO_MANIFEST_DIR",
            "CARGO_PKG_NAME",
            "CARGO_HOME",
        ];
        assert_eq!(in_the_way(&fine), None);
        let fine = [
            "CARGO_BUILD_WARNINGS",
            "CARGO_TERM_COLOR",
            "RUSTUP_TOOLCHAIN",
        ];
        assert_eq!(in_the_way(&fine), None);
    }

    #[test]
    fn nothing_is_built_when_the_build_would_be_another_one() {
        let folder = Folder::new();
        let build = |target, name: &str| {
            build(
                target,
                folder.path(),
                &folder.path().join("out"),
                [name.into()],
            )
        };
        let error = build("x86_64-unknown-freebsd", "PATH").unwrap_err();
        assert!(error.contains("not a target of a release"), "{error}");
        let error = build(TARGETS[0], "RUSTFLAGS").unwrap_err();
        assert!(error.contains("RUSTFLAGS is set"), "{error}");
        assert!(!folder.path().join("out").exists());
    }

    #[test]
    fn a_build_uses_its_own_host_and_the_lock_file_that_is_committed() {
        let folder = Folder::new();
        let build = |target| build(target, folder.path(), &folder.path().join("out"), []);
        let host = output(Command::new("rustc").args(["--print", "host-tuple"])).unwrap();
        let host = host.trim();
        for target in TARGETS
            .iter()
            .filter(|target| right_host(target, host).is_err())
        {
            let error = build(target).unwrap_err();
            assert!(error.contains("is built by the compiler of"), "{error}");
        }
        if !TARGETS.contains(&host) || right_host(host, host).is_err() {
            return;
        }
        // It needs nothing from another project, so Cargo asks no registry.
        folder.file(
            "Cargo.toml",
            "[package]\nname = \"ferrocup_cli\"\nversion = \"0.0.1\"\nedition = \"2024\"\n\
             [[bin]]\nname = \"ferr\"\npath = \"main.rs\"\n[workspace]\n",
        );
        folder.file("main.rs", "fn main() {}");
        build(host).unwrap_err();
        assert!(!folder.path().join("Cargo.lock").exists());
        folder.file(
            "Cargo.lock",
            "version = 4\n\n[[package]]\nname = \"ferrocup_cli\"\nversion = \"0.0.1\"\n",
        );
        let line = build(host).unwrap();
        assert!(line.starts_with(&format!("sha256-{host}=")), "{line}");
    }

    #[test]
    fn a_target_is_built_on_the_one_host_that_the_job_has_for_it() {
        for target in TARGETS {
            for host in TARGETS {
                let right = if target.ends_with("-musl") {
                    host == target.replace("musl", "gnu")
                } else if target.ends_with("-apple-darwin") {
                    host == "aarch64-apple-darwin"
                } else {
                    host == target
                };
                assert_eq!(
                    right_host(target, host).is_ok(),
                    right,
                    "{target} on {host}"
                );
            }
        }
    }
}
