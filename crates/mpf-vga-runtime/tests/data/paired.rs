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
        "vga-dll",
    ]);
    if target == Target::X86 {
        c.args(["--target", target.triple()]);
    }
    Ok(c)
}
fn installed_cargo() -> Result<PathBuf> {
    let cargo = env::var_os("MPF_CARGO")
        .or_else(|| option_env!("CARGO").map(Into::into))
        .map(PathBuf::from)
        .ok_or("set MPF_CARGO to an absolute installed cargo binary (not a rustup shim)")?;
    let real = cargo
        .canonicalize()
        .map_err(|e| format!("MPF_CARGO {}: {e}", cargo.display()))?;
    if !cargo.is_absolute() || !real.is_file() || real.file_name() != Some(OsStr::new("cargo")) {
        return Err(
            "MPF_CARGO must be an absolute installed cargo binary, not a rustup shim".into(),
        );
    }
    let rustc = real.parent().ok_or("cargo parent")?.join("rustc");
    if !rustc.is_file()
        || rustc.canonicalize().map_err(|e| e.to_string())?.file_name() != Some(OsStr::new("rustc"))
    {
        return Err("installed rustc must be next to MPF_CARGO".into());
    }
    Ok(real)
}
// Archive any previous output, then require a successful builder invocation and
// a new regular file. A failed builder can never silently fall back to stale PE.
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
            let archive = work.join("pre-build-vga.dll");
            if archive.try_exists().map_err(|e| e.to_string())? {
                return Err("pre-build archive already exists".into());
            }
            fs::rename(&output, archive).map_err(|e| e.to_string())?
        }
        Ok(_) => return Err("candidate output is not a regular file".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.to_string()),
    }
    Ok(output)
}
fn build(root: &Path, work: &Path, target: Target) -> Result<Vec<u8>> {
    let cargo = installed_cargo()?;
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
        return Err("fresh builder output is not an in-target regular file".into());
    }
    let image = fs::read(&output).map_err(|e| e.to_string())?;
    pe::audit(&image, target)?;
    pe::marker(&image, false)?;
    write_new(&work.join("fresh-candidate.dll"), &image)?;
    Ok(image)
}
#[test]
#[ignore = "explicit opt-in; mandatory bwrap, Wine 11.22, MinGW, pinned sources and direct installed MPF_CARGO; builds fresh candidate"]
fn native_vga_matches_wine() -> Result<()> {
    if env::var_os("MPF_VGA_RUNTIME_LIVE").as_deref() != Some(OsStr::new("1")) {
        return Err("set MPF_VGA_RUNTIME_LIVE=1".into());
    }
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
        if i % 3 != 0 {
            version_resource::compare(&trace::versions(a)?, &trace::versions(b)?)?;
        }
    }
    Ok(())
}
#[test]
#[ignore = "host-only existing candidate PE audit; does not build or execute Wine and does not establish live parity"]
fn native_candidate_pe_is_data_only() -> Result<()> {
    let target = Target::options()?;
    let path = root()?.join(target.candidate());
    let b = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    pe::audit(&b, target)?;
    pe::marker(&b, false)
}
