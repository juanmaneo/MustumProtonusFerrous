//! Pre-build archival checks, adapted from the wmilib runtime oracle.
use super::{fs, Path, PathBuf, Result, Target};

pub fn archive_previous(root: &Path, work: &Path, target: Target) -> Result<PathBuf> {
    let mut parent = root.join("target");
    if !root.is_absolute()
        || root.canonicalize().map_err(|e| e.to_string())? != root
        || !root.is_dir()
        || parent.canonicalize().map_err(|e| e.to_string())? != parent
        || !parent.is_dir()
        || !work.starts_with(&parent)
        || work.canonicalize().map_err(|e| e.to_string())? != work
        || !work.is_dir()
    {
        return Err("unsafe target/archive path".into());
    }
    let output = root.join(target.candidate());
    for component in output
        .parent()
        .ok_or("output parent")?
        .strip_prefix(&parent)
        .map_err(|e| e.to_string())?
        .components()
    {
        parent.push(component);
        match fs::create_dir(&parent) {
            Ok(()) => (),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
            Err(e) => return Err(e.to_string()),
        }
        if parent.canonicalize().map_err(|e| e.to_string())? != parent || !parent.is_dir() {
            return Err("candidate directory escapes target".into());
        }
    }
    let archive = work.join("pre-build-pwrshplugin.dll");
    // symlink_metadata also rejects dangling links and nonregular collisions.
    match fs::symlink_metadata(&archive) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.to_string()),
        Ok(_) => return Err("archive exists".into()),
    }
    match fs::symlink_metadata(&output) {
        Ok(meta) if meta.file_type().is_file() => {
            fs::rename(&output, archive).map_err(|e| e.to_string())?
        }
        Ok(_) => return Err("output is not a regular file".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.to_string()),
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{root, sandbox, write_new, EVIDENCE};
    use std::os::unix::{fs::symlink, net::UnixListener};

    // Even escape sentinels and socket fixtures are below the real repo target.
    // Keep cleanup attached to the fixture so assertion unwinds also remove it.
    struct TestRoot(PathBuf);
    impl TestRoot {
        fn new() -> Self {
            Self(sandbox::fresh_in(&root().unwrap(), EVIDENCE, "archive").unwrap())
        }
        fn repo(&self) -> PathBuf {
            self.0.join("repo")
        }
        fn work(&self) -> PathBuf {
            let work = self.repo().join("target/artifacts");
            fs::create_dir_all(&work).unwrap();
            work
        }
    }
    impl Drop for TestRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn assert_absent(path: &Path) {
        assert_eq!(
            fs::symlink_metadata(path).unwrap_err().kind(),
            std::io::ErrorKind::NotFound,
            "{}",
            path.display()
        );
    }
    fn socket(fixture: &TestRoot, destination: &Path) -> UnixListener {
        // Bind short, then move the socket inode to avoid sockaddr_un's limit.
        let short = fixture.0.join("s");
        let listener = UnixListener::bind(&short).unwrap();
        fs::rename(short, destination).unwrap();
        listener
    }

    #[test]
    fn accepts_absent_and_regular_outputs_preserving_all_bytes() {
        for target in [Target::X64, Target::X86] {
            for bytes in [
                b"".as_slice(),
                b"\0previous\r\n\xff\x80pwrshplugin.dll\0".as_slice(),
            ] {
                let fixture = TestRoot::new();
                let work = fixture.work();
                let output = fixture.repo().join(target.candidate());
                let archive = work.join("pre-build-pwrshplugin.dll");
                for _ in 0..2 {
                    assert_eq!(
                        archive_previous(&fixture.repo(), &work, target),
                        Ok(output.clone())
                    );
                    assert!(output.parent().unwrap().is_dir());
                    assert_absent(&output);
                    assert_absent(&archive);
                }
                write_new(&output, bytes).unwrap();
                assert_eq!(
                    archive_previous(&fixture.repo(), &work, target),
                    Ok(output.clone())
                );
                assert_absent(&output);
                assert!(fs::symlink_metadata(&archive)
                    .unwrap()
                    .file_type()
                    .is_file());
                assert_eq!(fs::read(&archive).unwrap(), bytes);
                write_new(&output, b"fresh candidate").unwrap();
                assert_eq!(fs::read(&archive).unwrap(), bytes);
                assert_eq!(fs::read(&output).unwrap(), b"fresh candidate");
            }
        }
    }

    #[test]
    fn rejects_each_candidate_ancestor_symlink_and_non_directory() {
        for target in [Target::X64, Target::X86] {
            let ancestors = if target == Target::X64 { 1 } else { 2 };
            for depth in 0..ancestors {
                for kind in ["outside", "inside", "dangling", "file"] {
                    let fixture = TestRoot::new();
                    let work = fixture.work();
                    let destination = if kind == "inside" {
                        fixture.repo().join("target/other")
                    } else {
                        fixture.0.join("outside-fixture-repo")
                    };
                    if kind != "dangling" && kind != "file" {
                        fs::create_dir(&destination).unwrap();
                        write_new(&destination.join("pwrshplugin.dll"), b"untouched\0\xff")
                            .unwrap();
                    }
                    let mut link = fixture.repo().join("target/pwrshplugin-runtime");
                    if depth == 1 {
                        fs::create_dir(&link).unwrap();
                        link.push("i686");
                    }
                    if kind == "file" {
                        write_new(&link, b"not a directory").unwrap();
                    } else {
                        symlink(&destination, &link).unwrap();
                    }
                    assert!(
                        archive_previous(&fixture.repo(), &work, target).is_err(),
                        "{target:?} depth={depth} {kind}"
                    );
                    assert_absent(&work.join("pre-build-pwrshplugin.dll"));
                    match kind {
                        "file" => assert_eq!(fs::read(&link).unwrap(), b"not a directory"),
                        "dangling" => {
                            assert_eq!(fs::read_link(&link).unwrap(), destination);
                            assert_absent(&destination);
                        }
                        _ => {
                            assert_eq!(fs::read_link(&link).unwrap(), destination);
                            assert_eq!(
                                fs::read(destination.join("pwrshplugin.dll")).unwrap(),
                                b"untouched\0\xff"
                            );
                            assert_eq!(fs::read_dir(&destination).unwrap().count(), 1);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn rejects_output_symlinks_and_nonregular_files_without_moving_them() {
        for target in [Target::X64, Target::X86] {
            for kind in ["symlink", "dangling", "directory", "socket"] {
                let fixture = TestRoot::new();
                let work = fixture.work();
                let output = fixture.repo().join(target.candidate());
                fs::create_dir_all(output.parent().unwrap()).unwrap();
                let sentinel = fixture.0.join("sentinel");
                write_new(&sentinel, b"do not move or overwrite").unwrap();
                let missing = fixture.0.join("missing");
                let _socket = match kind {
                    "symlink" => {
                        symlink(&sentinel, &output).unwrap();
                        None
                    }
                    "dangling" => {
                        symlink(&missing, &output).unwrap();
                        None
                    }
                    "directory" => {
                        fs::create_dir(&output).unwrap();
                        write_new(&output.join("child"), b"retained").unwrap();
                        None
                    }
                    "socket" => Some(socket(&fixture, &output)),
                    _ => unreachable!(),
                };
                assert_eq!(
                    archive_previous(&fixture.repo(), &work, target).unwrap_err(),
                    "output is not a regular file",
                    "{target:?} {kind}"
                );
                assert!(fs::symlink_metadata(&output).is_ok());
                assert_eq!(fs::read(&sentinel).unwrap(), b"do not move or overwrite");
                assert_absent(&work.join("pre-build-pwrshplugin.dll"));
                assert_absent(&missing);
                match kind {
                    "symlink" => assert_eq!(fs::read_link(&output).unwrap(), sentinel),
                    "dangling" => assert_eq!(fs::read_link(&output).unwrap(), missing),
                    "directory" => assert_eq!(fs::read(output.join("child")).unwrap(), b"retained"),
                    _ => (),
                }
            }
        }
    }

    #[test]
    fn rejects_every_archive_collision_with_or_without_previous_output() {
        for target in [Target::X64, Target::X86] {
            for kind in ["file", "directory", "symlink", "dangling", "socket"] {
                for previous in [false, true] {
                    let fixture = TestRoot::new();
                    let work = fixture.work();
                    let output = archive_previous(&fixture.repo(), &work, target).unwrap();
                    if previous {
                        write_new(&output, b"previous candidate\0\xff").unwrap();
                    }
                    let archive = work.join("pre-build-pwrshplugin.dll");
                    let sentinel = fixture.0.join("sentinel");
                    write_new(&sentinel, b"archive sentinel").unwrap();
                    let missing = fixture.0.join("missing");
                    let _socket = match kind {
                        "file" => {
                            write_new(&archive, b"older archive\0\xff").unwrap();
                            None
                        }
                        "directory" => {
                            fs::create_dir(&archive).unwrap();
                            write_new(&archive.join("child"), b"retained").unwrap();
                            None
                        }
                        "symlink" => {
                            symlink(&sentinel, &archive).unwrap();
                            None
                        }
                        "dangling" => {
                            symlink(&missing, &archive).unwrap();
                            None
                        }
                        "socket" => Some(socket(&fixture, &archive)),
                        _ => unreachable!(),
                    };
                    assert_eq!(
                        archive_previous(&fixture.repo(), &work, target).unwrap_err(),
                        "archive exists",
                        "{target:?} {kind} previous={previous}"
                    );
                    if previous {
                        assert_eq!(fs::read(&output).unwrap(), b"previous candidate\0\xff");
                    } else {
                        assert_absent(&output);
                    }
                    assert_eq!(fs::read(&sentinel).unwrap(), b"archive sentinel");
                    assert!(fs::symlink_metadata(&archive).is_ok());
                    match kind {
                        "file" => assert_eq!(fs::read(&archive).unwrap(), b"older archive\0\xff"),
                        "directory" => {
                            assert_eq!(fs::read(archive.join("child")).unwrap(), b"retained")
                        }
                        "symlink" => assert_eq!(fs::read_link(&archive).unwrap(), sentinel),
                        "dangling" => assert_eq!(fs::read_link(&archive).unwrap(), missing),
                        _ => (),
                    }
                    assert_absent(&missing);
                }
            }
        }
    }

    #[test]
    fn rejects_unsafe_work_paths_without_moving_output() {
        for target in [Target::X64, Target::X86] {
            let fixture = TestRoot::new();
            let work = fixture.work();
            let output = archive_previous(&fixture.repo(), &work, target).unwrap();
            write_new(&output, b"previous candidate").unwrap();
            let outside = fixture.0.join("outside-fixture-repo");
            let sibling = fixture.repo().join("target-sibling");
            let link = fixture.repo().join("target/linked-work");
            let alias = fixture.repo().join("target/aliased-work");
            let regular = fixture.repo().join("target/work-file");
            fs::create_dir(&outside).unwrap();
            fs::create_dir(&sibling).unwrap();
            symlink(&outside, &link).unwrap();
            symlink(&work, &alias).unwrap();
            write_new(&regular, b"not a directory").unwrap();
            for bad in [
                outside.clone(),
                sibling.clone(),
                fixture.repo(),
                fixture.repo().join("target/missing"),
                regular.clone(),
                link.clone(),
                link.join("missing"),
                alias,
                work.join("../artifacts"),
                fixture.repo().join("target/../target-sibling"),
                work.strip_prefix(root().unwrap()).unwrap().to_path_buf(),
            ] {
                assert!(
                    archive_previous(&fixture.repo(), &bad, target).is_err(),
                    "accepted unsafe work {}",
                    bad.display()
                );
                assert_eq!(fs::read(&output).unwrap(), b"previous candidate");
                assert_absent(&work.join("pre-build-pwrshplugin.dll"));
            }
            assert_eq!(fs::read(&regular).unwrap(), b"not a directory");
            assert_eq!(fs::read_link(&link).unwrap(), outside);
            assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
            assert_eq!(fs::read_dir(&sibling).unwrap().count(), 0);
        }
    }

    #[test]
    fn rejects_symlinked_target_before_creating_candidate_directories() {
        for target in [Target::X64, Target::X86] {
            let fixture = TestRoot::new();
            fs::create_dir(fixture.repo()).unwrap();
            let outside = fixture.0.join("outside-fixture-repo");
            let work = outside.join("artifacts");
            fs::create_dir_all(&work).unwrap();
            let link = fixture.repo().join("target");
            symlink(&outside, &link).unwrap();
            assert_eq!(
                archive_previous(&fixture.repo(), &link.join("artifacts"), target).unwrap_err(),
                "unsafe target/archive path"
            );
            assert_eq!(fs::read_link(&link).unwrap(), outside);
            assert_eq!(fs::read_dir(&outside).unwrap().count(), 1);
            assert_eq!(fs::read_dir(&work).unwrap().count(), 0);
        }
    }

    #[test]
    fn rejects_aliased_or_relative_repository_roots_without_moving_output() {
        for target in [Target::X64, Target::X86] {
            let fixture = TestRoot::new();
            let work = fixture.work();
            let output = archive_previous(&fixture.repo(), &work, target).unwrap();
            write_new(&output, b"previous candidate").unwrap();
            let alias = fixture.0.join("repo-link");
            symlink(fixture.repo(), &alias).unwrap();
            for bad in [
                alias.clone(),
                fixture
                    .repo()
                    .strip_prefix(root().unwrap())
                    .unwrap()
                    .to_path_buf(),
            ] {
                assert!(archive_previous(&bad, &work, target).is_err());
                assert_eq!(fs::read(&output).unwrap(), b"previous candidate");
                assert_absent(&work.join("pre-build-pwrshplugin.dll"));
            }
            assert_eq!(fs::read_link(alias).unwrap(), fixture.repo());
        }
    }
}
