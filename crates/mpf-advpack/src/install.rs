//! Portable decisions and injected orchestration from Wine's `install.c`.

use crate::{
    get_parameter, parse_decimal_prefix, parse_launch_inf_section_ex, wide_prefix, AdvpackError,
    Hresult, S_OK,
};

/// Failures detected before any Windows installation operation is attempted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallError {
    InvalidArgument,
    /// Both LaunchINFSection variants return ADV_FAILURE (1) for a null command line.
    NullCommandLine,
    RelativePaths,
    /// Wine dereferences a null INF pointer. This port rejects that undefined input.
    MissingInf,
    /// LaunchINFSectionEx leaves dwFlags uninitialized when its fourth field is empty.
    UninitializedFlags,
}

/// Observations normally obtained from GetCurrentDirectory, GetWindowsDirectory and
/// GetFileAttributes(current_directory + "\\" + INF). No host paths are accessed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallEnvironment {
    pub current_dir: Vec<u16>,
    pub windows_dir: Vec<u16>,
    pub inf_in_current_dir: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfInstallPlan {
    pub inf_filename: Vec<u16>,
    pub section: Vec<u16>,
    pub working_dir: Vec<u16>,
    pub open_path: Vec<u16>,
    pub flags: u32,
}

/// The string portion of install_init/get_working_dir, before SetupOpenInfFileW.
/// Strings may include a terminating NUL. Returned strings do not include it.
/// Fixed-size C buffer overflows and allocation failures are not emulated.
pub fn plan_inf_install(
    inf: Option<&[u16]>,
    section: Option<&[u16]>,
    directory: Option<&[u16]>,
    flags: u32,
    environment: &InstallEnvironment,
) -> Result<InfInstallPlan, InstallError> {
    let inf = wide_prefix(inf.ok_or(InstallError::MissingInf)?);
    let separator = inf.iter().rposition(|&unit| unit == u16::from(b'\\'));
    // Wine's wcsrchr pointer includes the separator in the duplicated filename.
    let inf_filename = separator.map_or(inf, |index| &inf[index..]).to_vec();
    let working_dir = if let Some(index) = separator {
        inf[..index].to_vec()
    } else if let Some(directory) = directory.map(wide_prefix).filter(|dir| !dir.is_empty()) {
        directory.to_vec()
    } else if environment.inf_in_current_dir {
        wide_prefix(&environment.current_dir).to_vec()
    } else {
        let mut directory = wide_prefix(&environment.windows_dir).to_vec();
        directory.extend("\\INF".encode_utf16());
        directory
    };
    let section = section
        .map(wide_prefix)
        .filter(|section| !section.is_empty())
        .map_or_else(
            || "DefaultInstall".encode_utf16().collect(),
            <[u16]>::to_vec,
        );
    let open_path = if flags & 1 != 0 {
        inf.to_vec()
    } else {
        let mut path = working_dir.clone();
        path.push(u16::from(b'\\'));
        path.extend_from_slice(&inf_filename);
        path
    };
    Ok(InfInstallPlan {
        inf_filename,
        section,
        working_dir,
        open_path,
        flags,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetupPlan {
    Process {
        command: Vec<u16>,
        directory: Vec<u16>,
    },
    Inf(InfInstallPlan),
}

/// RunSetupCommandW's validation and routing. Title, reserved and UPDHLPDLLS
/// have no implemented effect in Wine. Process creation is left to the caller.
pub fn plan_run_setup(
    command: Option<&[u16]>,
    section: Option<&[u16]>,
    directory: Option<&[u16]>,
    flags: u32,
    environment: &InstallEnvironment,
) -> Result<SetupPlan, InstallError> {
    let command = command.ok_or(InstallError::InvalidArgument)?;
    let directory = directory.ok_or(InstallError::InvalidArgument)?;
    if flags & 1 == 0 {
        return Ok(SetupPlan::Process {
            command: wide_prefix(command).to_vec(),
            directory: wide_prefix(directory).to_vec(),
        });
    }
    plan_inf_install(Some(command), section, Some(directory), flags, environment)
        .map(SetupPlan::Inf)
}

/// LaunchINFSectionW parses INF, section and LIS flags (not RSC flags).
pub fn plan_launch_inf_section(
    command: Option<&[u16]>,
    environment: &InstallEnvironment,
) -> Result<InfInstallPlan, InstallError> {
    let mut buffer = command.ok_or(InstallError::NullCommandLine)?.to_vec();
    buffer.push(0);
    let mut position = Some(0);
    let inf = get_parameter(&mut buffer, &mut position, u16::from(b','), true).map(<[u16]>::to_vec);
    let section =
        get_parameter(&mut buffer, &mut position, u16::from(b','), true).map(<[u16]>::to_vec);
    let lis_flags = get_parameter(&mut buffer, &mut position, u16::from(b','), true)
        .map_or(0, parse_decimal_prefix);
    let flags = (lis_flags & 3) << 2;
    plan_inf_install(inf.as_deref(), section.as_deref(), None, flags, environment)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CabExtraction {
    pub cabinet: Vec<u16>,
    pub directory: Vec<u16>,
    /// Passed verbatim as ExtractFilesW's colon-separated filter, not a basename.
    pub file_list: Vec<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecuteCabPlan {
    pub extraction: Option<CabExtraction>,
    pub install: InfInstallPlan,
}

/// ExecuteCabW extracts only when cabinet, INF and source directory are nonempty.
pub fn plan_execute_cab(
    cabinet: Option<&[u16]>,
    inf: Option<&[u16]>,
    section: Option<&[u16]>,
    source: &[u16],
    flags: u32,
    environment: &InstallEnvironment,
) -> Result<ExecuteCabPlan, InstallError> {
    let inf = wide_prefix(inf.ok_or(InstallError::MissingInf)?);
    let source = wide_prefix(source);
    let extraction = cabinet
        .map(wide_prefix)
        .filter(|cab| !cab.is_empty() && !inf.is_empty() && !source.is_empty())
        .map(|cabinet| CabExtraction {
            cabinet: cabinet.to_vec(),
            directory: source.to_vec(),
            file_list: inf.to_vec(),
        });
    let install = plan_inf_install(Some(inf), section, Some(source), flags, environment)?;
    Ok(ExecuteCabPlan {
        extraction,
        install,
    })
}

/// Uses the existing LaunchINFSectionEx parser but refuses to execute Wine's
/// undefined cases (null INF or uninitialized flags). The reboot field is ignored.
pub fn plan_launch_inf_section_ex(
    command: Option<&[u16]>,
    environment: &InstallEnvironment,
) -> Result<ExecuteCabPlan, InstallError> {
    let parsed = parse_launch_inf_section_ex(command.ok_or(InstallError::NullCommandLine)?)
        .map_err(|_| InstallError::RelativePaths)?;
    let inf = parsed.inf.as_deref().ok_or(InstallError::MissingInf)?;
    let flags = parsed.flags.ok_or(InstallError::UninitializedFlags)?;
    let source = match parsed.source_dir.as_deref() {
        Some(source) => source,
        None => &[],
    };
    plan_execute_cab(
        parsed.cab.as_deref(),
        Some(inf),
        parsed.section.as_deref(),
        source,
        flags,
        environment,
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallStage {
    Initialize,
    SetupApi,
    Advanced,
}

/// ExecuteCabW's control flow over supplied services. The callback owning an INF
/// handle must release it on every exit (e.g. via RAII). Planning does not open it.
/// Extraction errors are intentionally discarded; later stages stop on != S_OK,
/// including positive success statuses. HRESULTs are preserved without translation.
pub fn execute_cab_with(
    plan: &ExecuteCabPlan,
    mut extract: impl FnMut(&CabExtraction) -> Hresult,
    mut install: impl FnMut(InstallStage, &InfInstallPlan) -> Hresult,
) -> Hresult {
    if let Some(extraction) = &plan.extraction {
        let _ = extract(extraction);
    }
    for stage in [
        InstallStage::Initialize,
        InstallStage::SetupApi,
        InstallStage::Advanced,
    ] {
        let status = install(stage, &plan.install);
        if status != S_OK {
            return status;
        }
    }
    S_OK
}

/// Only an successfully retrieved integer equal to one triggers IsNTAdmin.
pub fn check_admin_rights(
    line_found: bool,
    field: Option<i32>,
    is_admin: impl FnOnce() -> bool,
) -> Result<(), AdvpackError> {
    if line_found && field == Some(1) && !is_admin() {
        Err(AdvpackError::Failed)
    } else {
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdvancedStage {
    CheckAdminRights,
    RunPreSetupCommands,
    RegisterOcxs,
    PerUserInstall,
    RunPostSetupCommands,
    DelDirs,
}

/// adv_install's order and short-circuit rule. The RegisterOcxs backend owns the
/// OleInitialize/OleUninitialize scope; INF reading and Windows effects are external.
pub fn run_advanced_install(mut run: impl FnMut(AdvancedStage) -> Hresult) -> Hresult {
    for stage in [
        AdvancedStage::CheckAdminRights,
        AdvancedStage::RunPreSetupCommands,
        AdvancedStage::RegisterOcxs,
        AdvancedStage::PerUserInstall,
        AdvancedStage::RunPostSetupCommands,
        AdvancedStage::DelDirs,
    ] {
        let status = run(stage);
        if status != S_OK {
            return status;
        }
    }
    S_OK
}
