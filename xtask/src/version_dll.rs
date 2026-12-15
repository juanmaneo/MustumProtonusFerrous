use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Builds the native x64 version.dll without installing tools or fetching dependencies.
pub fn build(root: &Path, cargo: &str) -> Result<PathBuf, String> {
    for name in ["version.def", "kernelbase-imports.def"] {
        let path = root.join("crates/mpf-version-runtime").join(name);
        if !path.is_file() {
            return Err(format!(
                "missing version runtime definition: {}",
                path.display()
            ));
        }
    }
    let artifacts = root.join("target/version-runtime");
    let temporary = artifacts.join("tmp");
    fs::create_dir_all(&temporary)
        .map_err(|error| format!("cannot create {}: {error}", temporary.display()))?;

    for (name, mut command) in build_steps(root, cargo) {
        println!("== {name}");
        run_step(name, &mut command)?;
    }
    let dll = artifacts.join("version.dll");
    if !dll.is_file() {
        return Err(format!("linker did not produce {}", dll.display()));
    }
    Ok(dll)
}

fn bounded(root: &Path, program: &str, duration: &str) -> Command {
    let mut command = Command::new("/usr/bin/timeout");
    command
        .args(["--kill-after=5s", duration, program])
        .current_dir(root)
        .env("TMPDIR", root.join("target/version-runtime/tmp"));
    command
}

fn build_steps(root: &Path, cargo: &str) -> [(&'static str, Command); 3] {
    let runtime = root.join("crates/mpf-version-runtime");
    let artifacts = root.join("target/version-runtime");
    let build = artifacts.join("build");
    let archive = build.join("x86_64-pc-windows-gnu/release/libmpf_version_runtime.a");
    let imports = artifacts.join("libkernelbase.a");

    let mut rust = bounded(root, cargo, "300s");
    rust.args([
        "rustc",
        "--locked",
        "--offline",
        "--lib",
        "-p",
        "mpf-version-runtime",
        "--target",
        "x86_64-pc-windows-gnu",
        "--release",
        "--target-dir",
    ])
    .arg(build)
    .args(["--", "-C", "panic=abort"]);

    let mut dlltool = bounded(root, "x86_64-w64-mingw32-dlltool", "30s");
    dlltool
        .args(["-m", "i386:x86-64", "-D", "kernelbase.dll", "-d"])
        .arg(runtime.join("kernelbase-imports.def"))
        .arg("-l")
        .arg(&imports);

    let mut linker = bounded(root, "x86_64-w64-mingw32-gcc", "60s");
    linker
        .args([
            "-shared",
            "-nostdlib",
            "-Wl,--entry,mpf_version_entry,--exclude-all-symbols",
            "-o",
        ])
        .arg(artifacts.join("version.dll"))
        .arg(runtime.join("version.def"))
        .arg(archive)
        .arg(imports)
        .args(["-lkernel32", "-lucrtbase"]);

    [
        ("build Rust version runtime", rust),
        ("generate kernelbase import library", dlltool),
        ("link version.dll", linker),
    ]
}

fn run_step(name: &str, command: &mut Command) -> Result<(), String> {
    let status = command
        .status()
        .map_err(|error| format!("cannot start {name}: {command:?}: {error}"))?;
    if !status.success() {
        return Err(format!("{name} failed with {status}: {command:?}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    fn args(command: &Command) -> Vec<String> {
        command
            .get_args()
            .map(|arg| arg.to_str().unwrap().to_owned())
            .collect()
    }

    #[test]
    fn rust_archive_command_matches_the_runtime_contract() {
        let steps = build_steps(Path::new("/workspace with spaces"), "custom-cargo");
        assert_eq!(
            args(&steps[0].1),
            [
                "--kill-after=5s",
                "300s",
                "custom-cargo",
                "rustc",
                "--locked",
                "--offline",
                "--lib",
                "-p",
                "mpf-version-runtime",
                "--target",
                "x86_64-pc-windows-gnu",
                "--release",
                "--target-dir",
                "/workspace with spaces/target/version-runtime/build",
                "--",
                "-C",
                "panic=abort",
            ]
        );
    }

    #[test]
    fn import_library_and_link_commands_match_the_runtime_contract() {
        let steps = build_steps(Path::new("/workspace with spaces"), "cargo");
        assert_eq!(
            args(&steps[1].1),
            [
                "--kill-after=5s",
                "30s",
                "x86_64-w64-mingw32-dlltool",
                "-m",
                "i386:x86-64",
                "-D",
                "kernelbase.dll",
                "-d",
                "/workspace with spaces/crates/mpf-version-runtime/kernelbase-imports.def",
                "-l",
                "/workspace with spaces/target/version-runtime/libkernelbase.a",
            ]
        );
        assert_eq!(
            args(&steps[2].1),
            [
                "--kill-after=5s",
                "60s",
                "x86_64-w64-mingw32-gcc",
                "-shared",
                "-nostdlib",
                "-Wl,--entry,mpf_version_entry,--exclude-all-symbols",
                "-o",
                "/workspace with spaces/target/version-runtime/version.dll",
                "/workspace with spaces/crates/mpf-version-runtime/version.def",
                "/workspace with spaces/target/version-runtime/build/x86_64-pc-windows-gnu/release/libmpf_version_runtime.a",
                "/workspace with spaces/target/version-runtime/libkernelbase.a",
                "-lkernel32",
                "-lucrtbase",
            ]
        );
    }

    #[test]
    fn every_step_is_bounded_and_keeps_temporary_files_under_target() {
        let root = Path::new("/workspace with spaces");
        let temporary = root.join("target/version-runtime/tmp");
        for (_, command) in build_steps(root, "cargo") {
            assert_eq!(command.get_program(), "/usr/bin/timeout");
            assert_eq!(command.get_current_dir(), Some(root));
            assert_eq!(
                command
                    .get_envs()
                    .find(|(name, _)| *name == OsStr::new("TMPDIR"))
                    .and_then(|(_, value)| value),
                Some(temporary.as_os_str())
            );
        }
    }

    #[test]
    fn successful_subcommands_are_accepted() {
        let root = crate::project_root();
        assert!(run_step("test command", &mut bounded(&root, "true", "5s")).is_ok());
    }

    #[test]
    fn failed_and_missing_tools_name_the_step_and_command() {
        let root = crate::project_root();
        for tool in ["false", "mpf-no-such-version-dll-tool"] {
            let error = run_step("test command", &mut bounded(&root, tool, "5s")).unwrap_err();
            assert!(error.contains("test command failed"), "{error}");
            assert!(error.contains(tool), "{error}");
            assert!(error.contains("exit status"), "{error}");
        }
    }

    #[test]
    fn failure_to_start_the_timeout_wrapper_is_reported() {
        let error = run_step(
            "test command",
            &mut Command::new("mpf-no-such-timeout-wrapper"),
        )
        .unwrap_err();
        assert!(error.contains("cannot start test command"), "{error}");
        assert!(error.contains("mpf-no-such-timeout-wrapper"), "{error}");
    }
}
