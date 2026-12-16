use super::*;
use std::process::Command;

pub fn build_command(root: &Path, work: &Path, cargo: &Path, target: Target) -> Result<Command> {
    if !cargo.is_absolute() {
        return Err("MPF_CARGO must be an absolute installed cargo binary".into());
    }
    let bin = cargo.parent().ok_or("cargo parent")?;
    let mut c = sandbox::bounded_build(root, work, cargo.as_os_str(), "180s");
    c.env(
        "PATH",
        env::join_paths([bin, Path::new("/usr/bin"), Path::new("/bin")])
            .map_err(|e| e.to_string())?,
    )
    .env("RUSTC", bin.join("rustc"))
    .args([
        "run",
        "--locked",
        "--offline",
        "--package",
        "xtask",
        "--",
        "msimsg-dll",
        "--target",
        target.triple(),
    ]);
    Ok(c)
}
fn installed_cargo() -> Result<PathBuf> {
    let cargo = PathBuf::from(
        env::var_os("MPF_CARGO")
            .ok_or("set MPF_CARGO to a direct installed stable cargo, not a rustup shim")?,
    );
    let real = cargo
        .canonicalize()
        .map_err(|e| format!("MPF_CARGO: {e}"))?;
    if !cargo.is_absolute() || !real.is_file() || real.file_name() != Some(OsStr::new("cargo")) {
        return Err("MPF_CARGO must be a direct installed cargo, not a rustup shim".into());
    }
    let rustc = real.parent().ok_or("cargo parent")?.join("rustc");
    if !rustc.is_file()
        || rustc.canonicalize().map_err(|e| e.to_string())?.file_name() != Some(OsStr::new("rustc"))
    {
        return Err("direct installed rustc must be next to MPF_CARGO".into());
    }
    Ok(real)
}
pub fn archive_previous(root: &Path, work: &Path, target: Target) -> Result<PathBuf> {
    let output = root.join(target.candidate());
    let mut parent = root.join("target");
    if parent.canonicalize().map_err(|e| e.to_string())? != parent {
        return Err("unsafe target".into());
    }
    for component in output
        .parent()
        .ok_or("candidate parent")?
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
            return Err("candidate parent escapes target".into());
        }
    }
    match fs::symlink_metadata(&output) {
        Ok(meta) if meta.file_type().is_file() => {
            let archive = work.join("pre-build-msimsg.dll");
            if archive.try_exists().map_err(|e| e.to_string())? {
                return Err("archive exists".into());
            }
            fs::rename(&output, archive).map_err(|e| e.to_string())?;
        }
        Ok(_) => return Err("candidate is not a regular file".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.to_string()),
    }
    Ok(output)
}
fn build(root: &Path, work: &Path, target: Target) -> Result<Vec<u8>> {
    let cargo = installed_cargo()?;
    let rustc = cargo.parent().ok_or("cargo parent")?.join("rustc");
    checked(
        bounded(root, work, rustc.as_os_str(), "10s").arg("--version"),
        work,
        "builder-rustc",
    )?;
    let version = text(&work.join("builder-rustc.stdout"))?;
    if !version.starts_with("rustc ")
        || version.contains("nightly")
        || version.contains("beta")
        || version.contains("dev")
    {
        return Err("builder requires installed stable rustc".into());
    }
    let output = archive_previous(root, work, target)?;
    checked(
        &mut build_command(root, work, &cargo, target)?,
        work,
        "build-candidate",
    )?;
    let meta = fs::symlink_metadata(&output).map_err(|e| {
        format!(
            "successful builder produced no fresh {}: {e}",
            output.display()
        )
    })?;
    if !meta.file_type().is_file() || output.canonicalize().map_err(|e| e.to_string())? != output {
        return Err("fresh output is not an in-target regular file".into());
    }
    let image = fs::read(&output).map_err(|e| e.to_string())?;
    image_audit(work, "fresh-candidate", &image, target, false)?;
    write_new(&work.join("fresh-candidate.dll"), &image)?;
    Ok(image)
}
#[test]
#[ignore = "explicit opt-in; establishes builtin baseline then builds a fresh native candidate; mandatory bwrap"]
fn native_msimsg_matches_wine() -> Result<()> {
    opt_in()?;
    let root = root()?;
    let target = Target::options()?;
    let work = setup(&root, target, "paired")?;
    let builtin = lane(&root, &work, target, None)?;
    let image = build(&root, &work, target)?;
    let native = lane(&root, &work, target, Some(&image))?;
    if builtin.len() != 6 || native.len() != 6 {
        return Err("missing paired observations".into());
    }
    for (i, (a, b)) in builtin.iter().zip(&native).enumerate() {
        trace::validate(&work, &format!("paired-{i}"), a, b)?;
    }
    write_new(&work.join("paired-summary.txt"), format!("PASS {}: 6 exact paired positive traces, 40 identity-checked positive handles (32 lifecycle payloads plus 8 inventories); each lane passed absent/altered/localized/missing and 4 wrong-handle controls; mandatory cleanup kill/wait succeeded\n", target.triple()))
}
