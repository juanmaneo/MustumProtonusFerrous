//! Opt-in behavioral checks against a real Wine process in a container.

use std::ffi::OsString;
use std::process::{Command, Output};

const DEFAULT_IMAGE: &str = "mpf-wine-oracle:bookworm";

/// Builds the Rust side's expected output for one probe.
type ExpectedOutput = fn() -> String;

/// The probes built into the oracle image, each with the Rust side's expected output.
const PROBES: &[(&str, ExpectedOutput)] = &[
    ("shlwapi", expected_shlwapi_output),
    ("shell32", expected_shell32_output),
    ("dsound", expected_dsound_output),
    ("winhttp", expected_winhttp_output),
    ("wininet", expected_wininet_output),
    ("bcrypt", expected_bcrypt_output),
    ("version", expected_version_output),
    ("advapi32", expected_advapi32_output),
    ("amstream", expected_amstream_output),
    ("atlthunk", mpf_atlthunk::oracle_expected_output),
    ("cards", mpf_cards::oracle_expected_output),
    ("cryptxml", mpf_cryptxml::oracle_expected_output),
    ("dataexchange", mpf_dataexchange::oracle_expected_output),
    ("dx8vb", mpf_dx8vb::oracle_expected_output),
    ("infosoft", mpf_infosoft::oracle_expected_output),
    ("l3codecx_ax", mpf_l3codecx_ax::oracle_expected_output),
    ("msident", mpf_msident::oracle_expected_output),
    ("msvdsp", mpf_msvdsp::oracle_expected_output),
    ("mswsock", mpf_mswsock::oracle_expected_output),
    ("nddeapi", mpf_nddeapi::oracle_expected_output),
    ("ntdsapi", mpf_ntdsapi::oracle_expected_output),
    ("wevtapi", mpf_wevtapi::oracle_expected_output),
    ("wmvdecod", mpf_wmvdecod::oracle_expected_output),
];

/// The container runtime executable and the local oracle image to run probes in.
#[derive(Debug)]
pub struct Runtime {
    program: OsString,
    image: OsString,
}

impl Runtime {
    /// Selects one Docker/Podman-compatible executable (not a shell command) and image.
    /// Empty values cause an oracle run to fail rather than select a default.
    #[must_use]
    pub fn new(program: impl Into<OsString>, image: impl Into<OsString>) -> Self {
        Self {
            program: program.into(),
            image: image.into(),
        }
    }

    /// Reads `MPF_CONTAINER_RUNTIME` (default `docker`) and `MPF_WINE_ORACLE_IMAGE`
    /// (default `mpf-wine-oracle:bookworm`), preserving native executable paths.
    /// Only unset variables use defaults; empty overrides fail when running an oracle.
    #[must_use]
    pub fn from_env() -> Self {
        Self::new(
            std::env::var_os("MPF_CONTAINER_RUNTIME").unwrap_or_else(|| "docker".into()),
            std::env::var_os("MPF_WINE_ORACLE_IMAGE").unwrap_or_else(|| DEFAULT_IMAGE.into()),
        )
    }
}

/// Runs the named probe in the Wine container and compares its output with the Rust
/// implementation. Returns a process exit code: 0 on a match, 1 on a mismatch or a
/// failed container run, invalid output, or empty configuration; 2 for an unknown
/// probe name.
/// The image must already exist locally: this command never pulls an image.
#[must_use]
pub fn run_named(dll: &str, runtime: &Runtime) -> u8 {
    match PROBES.iter().find(|(name, _)| *name == dll) {
        Some((_, expected)) => run_probe(runtime, dll, &expected()),
        None => {
            eprintln!("unknown oracle probe: {dll}");
            2
        }
    }
}

fn run_probe(runtime: &Runtime, dll: &str, expected: &str) -> u8 {
    if runtime.program.is_empty() {
        eprintln!("MPF_CONTAINER_RUNTIME must not be empty; select a Docker/Podman executable path (no shell arguments); see SOURCES.md");
        return oracle_failure();
    }
    if runtime.image.is_empty() {
        eprintln!("MPF_WINE_ORACLE_IMAGE must not be empty; select a locally provisioned Wine oracle image; see SOURCES.md");
        return oracle_failure();
    }

    let mut command = Command::new(&runtime.program);
    command
        .args(["run", "--rm", "--pull=never", "--network", "none", "--"])
        .arg(&runtime.image)
        .arg(dll);
    eprintln!("Wine oracle command: {command:?}");
    let output = match command.output() {
        Ok(output) => output,
        Err(error) => {
            eprintln!(
                "failed to start container runtime: {error} (kind={:?}, os_error={:?})",
                error.kind(),
                error.raw_os_error()
            );
            return oracle_failure();
        }
    };
    judge(dll, expected, &output)
}

fn oracle_failure() -> u8 {
    eprintln!("oracle check failed, not skipped; configure MPF_CONTAINER_RUNTIME with one Docker/Podman executable path and MPF_WINE_ORACLE_IMAGE with a locally provisioned image containing this probe; images are never pulled automatically; see SOURCES.md");
    1
}

fn judge(dll: &str, expected: &str, output: &Output) -> u8 {
    if !output.status.success() {
        eprintln!(
            "Wine oracle container failed ({}); stdout:\n{}\nstderr:\n{}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return oracle_failure();
    }

    let actual = match std::str::from_utf8(&output.stdout) {
        Ok(text) => text,
        Err(error) => {
            eprintln!(
                "Wine oracle stdout is not UTF-8: {error}; stdout:\n{}\nstderr:\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            return oracle_failure();
        }
    };
    let mut lines = actual.lines();
    let Some(version) = lines
        .next()
        .and_then(|line| line.strip_prefix("oracle_version="))
        .filter(|value| !value.trim().is_empty())
    else {
        eprintln!(
            "Wine oracle did not report its version (expected a non-empty oracle_version= first line); stdout:\n{actual}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        return oracle_failure();
    };
    let actual_probe = lines.collect::<Vec<_>>().join("\n");
    println!("Wine oracle: {version}");
    if actual_probe == expected {
        println!(
            "{dll} oracle: all {} observations match",
            expected.lines().count()
        );
        return 0;
    }

    eprintln!("{dll} behavior differs from the Wine oracle");
    eprintln!("--- Rust ---\n{expected}\n--- Wine ---\n{actual_probe}");
    oracle_failure()
}

fn expected_shlwapi_output() -> String {
    let path = wide("dir\\file.txt");
    let unc = wide("\\\\server\\share");
    let drive_path = wide("C:\\folder");
    let logical = mpf_shlwapi::str_cmp_logical(Some(&wide("file2")), Some(&wide("file10")));
    let logical = (logical > 0) as i32 - (logical < 0) as i32;
    format!(
        "path_find_file_name={}\npath_find_extension={}\npath_is_relative_file_url={}\npath_is_unc={}\npath_is_root_unc={}\npath_skip_root_drive={}\nstr_cmp_logical={}\nstr_to_int={}",
        mpf_shlwapi::path_find_file_name(&path),
        mpf_shlwapi::path_find_extension(&path),
        i32::from(mpf_shlwapi::path_is_relative(&wide("file://folder/test.txt"))),
        i32::from(mpf_shlwapi::path_is_unc(&unc)),
        i32::from(mpf_shlwapi::path_is_root(&unc)),
        mpf_shlwapi::path_skip_root(&drive_path).map_or(-1, |value| value as isize),
        logical,
        mpf_shlwapi::str_to_int(&wide("-55")),
    )
}

fn expected_shell32_output() -> String {
    let base = [3, 0, 0xaa, 0, 0];
    let item = [4, 0, 0xbb, 0xcc];
    let append = mpf_shell32::il_append_id(&base, &item, true);
    let prepend = mpf_shell32::il_append_id(&base, &item, false);
    format!(
        "append_ok={}\nappend_size={}\nappend_first_cb={}\nappend_second_cb={}\nprepend_ok={}\nprepend_size={}\nprepend_first_cb={}\nprepend_second_cb={}",
        u8::from(append.is_some()),
        append.as_deref().and_then(mpf_shell32::il_get_size).unwrap_or(0),
        item_id_size(append.as_deref(), 0),
        item_id_size(append.as_deref(), 3),
        u8::from(prepend.is_some()),
        prepend.as_deref().and_then(mpf_shell32::il_get_size).unwrap_or(0),
        item_id_size(prepend.as_deref(), 0),
        item_id_size(prepend.as_deref(), 4),
    )
}

fn expected_dsound_output() -> String {
    let factory = &mpf_dsound::CLASS_FACTORIES[0];
    let mut unknown = None;
    let unknown_status = mpf_dsound::class_factory_query_interface(
        factory,
        &mpf_dsound::IID_UNKNOWN,
        Some(&mut unknown),
    );
    let same = unknown.is_some_and(|queried| std::ptr::eq(queried, factory));

    let mut unsupported = Some(factory);
    let unsupported_status = mpf_dsound::class_factory_query_interface(
        factory,
        &mpf_dsound::Guid {
            data1: 0xdead_beef,
            data2: 0,
            data3: 0,
            data4: [0; 8],
        },
        Some(&mut unsupported),
    );
    let null_status = mpf_dsound::class_factory_query_interface(
        factory,
        &mpf_dsound::Guid {
            data1: 0xdead_beef,
            data2: 0,
            data3: 0,
            data4: [0; 8],
        },
        None,
    );

    let mut speaker_config = 0xdead_beef;
    let get_status = mpf_dsound::get_speaker_config(None, Some(&mut speaker_config));
    let get_null_status = mpf_dsound::get_speaker_config(None, None);
    let set_status = mpf_dsound::set_speaker_config(false, mpf_dsound::DSSPEAKER_STEREO);
    let (cooperative_status, _) =
        mpf_dsound::set_cooperative_level(None, mpf_dsound::DSSCL_NORMAL, |_| {
            panic!("uninitialized devices do not reopen")
        });
    let mut certified = 0xdead_beef;
    let certification_status = mpf_dsound::verify_certification(None, &mut certified);
    let certification_null_status = mpf_dsound::verify_certification(None, &mut certified);
    let compact_status = mpf_dsound::compact(None);
    let mut caps = mpf_dsound::DirectSoundCaps {
        size: mpf_dsound::DSCAPS_SIZE,
        flags: 0xdead_beef,
        ..mpf_dsound::DirectSoundCaps::default()
    };
    let caps_status = mpf_dsound::get_caps(None, Some(&mut caps));
    let caps_null_status = mpf_dsound::get_caps(None, None);

    format!(
        "query_iunknown=0x{unknown_status:08x},same={}\nquery_unsupported=0x{unsupported_status:08x},ppv_null={}\nquery_null_out=0x{null_status:08x}\nspeaker_get_uninitialized=0x{get_status:08x},unchanged={}\nspeaker_get_null_uninitialized=0x{get_null_status:08x}\nspeaker_set_uninitialized=0x{set_status:08x}\ncooperative_uninitialized=0x{cooperative_status:08x}\ncaps_uninitialized=0x{caps_status:08x},unchanged={}\ncaps_null_uninitialized=0x{caps_null_status:08x}\ncertification_uninitialized=0x{certification_status:08x},unchanged={}\ncertification_null_uninitialized=0x{certification_null_status:08x}\ncompact_uninitialized=0x{compact_status:08x}",
        u8::from(same),
        u8::from(unsupported.is_none()),
        u8::from(speaker_config == 0xdead_beef),
        u8::from(caps.flags == 0xdead_beef),
        u8::from(certified == 0xdead_beef),
    )
}

fn expected_winhttp_output() -> String {
    crack_line("http://h:4294967296/")
}

fn crack_line(url: &str) -> String {
    let slots = mpf_winhttp::crack::Slots {
        scheme: mpf_winhttp::crack::Slot::Unrequested,
        user: mpf_winhttp::crack::Slot::Unrequested,
        password: mpf_winhttp::crack::Slot::Unrequested,
        host: mpf_winhttp::crack::Slot::Unrequested,
        path: mpf_winhttp::crack::Slot::Unrequested,
        extra: mpf_winhttp::crack::Slot::Unrequested,
    };
    match mpf_winhttp::crack::crack_url(&wide(url), 0, &slots) {
        Ok(cracked) => format!("crack=1 port={}", cracked.port),
        Err(error) => format!("crack=0 error={error}"),
    }
}

fn expected_wininet_output() -> String {
    let formatted = mpf_wininet::date::format_http_date(2005, 1, 5, 7, 12, 6, 35);
    let formatted = formatted.as_deref().unwrap_or("failed");
    format!("rfc1123={formatted}")
}

fn expected_bcrypt_output() -> String {
    let mut enabled = true;
    let status = mpf_bcrypt::get_fips_algorithm_mode(Some(&mut enabled));
    let null_status = mpf_bcrypt::get_fips_algorithm_mode(None);
    format!(
        "status={:08x} enabled={} null_status={:08x}",
        status.code(),
        u8::from(enabled),
        null_status.code()
    )
}

fn expected_version_output() -> String {
    let null_srcdir = mpf_version::validate_ver_install_file_source(None, Some(b"source.dll"))
        .err()
        .unwrap_or(0);
    let null_srcfilename = mpf_version::validate_ver_install_file_source(Some(b"."), None)
        .err()
        .unwrap_or(0);
    format!("null_srcdir=0x{null_srcdir:08x}\nnull_srcfilename=0x{null_srcfilename:08x}")
}

fn expected_advapi32_output() -> String {
    let mut registry = mpf_advapi32::Registry::new();
    let child_status = registry
        .reg_create_key_ex_w(
            mpf_advapi32::RootKey::CurrentUser,
            "Software\\MustumOracleAdvapi32NestedCreate\\Parent\\Child",
        )
        .map(|_| mpf_advapi32::ERROR_SUCCESS)
        .unwrap_or_else(|error| error);
    let parent_status = registry
        .reg_open_key_ex_w(
            mpf_advapi32::RootKey::CurrentUser,
            "Software\\MustumOracleAdvapi32NestedCreate\\Parent",
        )
        .map(|_| mpf_advapi32::ERROR_SUCCESS)
        .unwrap_or_else(|error| error);
    format!("create_nested={child_status}\nopen_parent={parent_status}")
}

fn expected_amstream_output() -> String {
    use mpf_amstream::audio_data::{AudioData, WaveFormat};

    let mut audio = AudioData::default();
    let get_null = audio.get_format(None);

    let mut current = WaveFormat {
        format_tag: 0xdead,
        channels: 0xdead,
        samples_per_sec: 0xdead_beef,
        avg_bytes_per_sec: 0xdead_beef,
        block_align: 0xdead,
        bits_per_sample: 0xdead,
        extra_size: 0xdead,
    };
    let default_status = audio.get_format(Some(&mut current));
    let default = current;

    let set_null = audio.set_format(None);
    let non_pcm = WaveFormat {
        format_tag: 0xfffe,
        channels: 2,
        samples_per_sec: 44_100,
        avg_bytes_per_sec: 176_400,
        block_align: 4,
        bits_per_sample: 16,
        extra_size: 22,
    };
    let set_non_pcm = audio.set_format(Some(&non_pcm));
    let pcm = WaveFormat {
        format_tag: 1,
        extra_size: 0,
        ..non_pcm
    };
    let set_pcm = audio.set_format(Some(&pcm));
    let updated_status = audio.get_format(Some(&mut current));

    format!(
        "get_null={:08x}\ndefault={:08x},{},{},{},{},{},{},{}\nset_null={:08x}\nset_non_pcm={:08x}\nset_pcm={:08x}\nupdated={:08x},{},{},{},{},{},{},{}",
        get_null,
        default_status,
        default.format_tag,
        default.channels,
        default.samples_per_sec,
        default.avg_bytes_per_sec,
        default.block_align,
        default.bits_per_sample,
        default.extra_size,
        set_null,
        set_non_pcm,
        set_pcm,
        updated_status,
        current.format_tag,
        current.channels,
        current.samples_per_sec,
        current.avg_bytes_per_sec,
        current.block_align,
        current.bits_per_sample,
        current.extra_size,
    )
}

fn item_id_size(pidl: Option<&[u8]>, offset: usize) -> u16 {
    pidl.and_then(|bytes| bytes.get(offset..offset + 2))
        .map(|header| u16::from_le_bytes([header[0], header[1]]))
        .unwrap_or(0)
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh_output(script: &str) -> Output {
        Command::new("sh").args(["-c", script]).output().unwrap()
    }

    fn missing_runtime() -> Runtime {
        Runtime::new("/nonexistent/mpf-oracle-runtime", DEFAULT_IMAGE)
    }

    #[test]
    fn shlwapi_probe_output_is_stable_and_covers_existing_apis() {
        assert_eq!(
            expected_shlwapi_output(),
            "path_find_file_name=4\npath_find_extension=8\npath_is_relative_file_url=1\npath_is_unc=1\npath_is_root_unc=1\npath_skip_root_drive=3\nstr_cmp_logical=-1\nstr_to_int=-55"
        );
    }

    #[test]
    fn shell32_probe_output_uses_single_item_append_contract() {
        assert_eq!(
            expected_shell32_output(),
            "append_ok=1\nappend_size=9\nappend_first_cb=3\nappend_second_cb=4\nprepend_ok=1\nprepend_size=9\nprepend_first_cb=4\nprepend_second_cb=3"
        );
    }

    #[test]
    fn dsound_probe_output_matches_query_interface_and_device_method_behavior() {
        assert_eq!(
            expected_dsound_output(),
            "query_iunknown=0x00000000,same=1\nquery_unsupported=0x80004002,ppv_null=1\nquery_null_out=0x80004003\nspeaker_get_uninitialized=0x887800aa,unchanged=1\nspeaker_get_null_uninitialized=0x887800aa\nspeaker_set_uninitialized=0x887800aa\ncooperative_uninitialized=0x887800aa\ncaps_uninitialized=0x887800aa,unchanged=1\ncaps_null_uninitialized=0x887800aa\ncertification_uninitialized=0x887800aa,unchanged=1\ncertification_null_uninitialized=0x887800aa\ncompact_uninitialized=0x887800aa"
        );
    }

    #[test]
    fn winhttp_probe_output_rejects_overflowing_port() {
        assert_eq!(expected_winhttp_output(), "crack=0 error=12005");
        assert_eq!(crack_line("http://h:80/"), "crack=1 port=80");
    }

    #[test]
    fn wininet_probe_output_formats_the_system_time() {
        assert_eq!(
            expected_wininet_output(),
            "rfc1123=Fri, 07 Jan 2005 12:06:35 GMT"
        );
    }

    #[test]
    fn bcrypt_probe_output_covers_success_and_null_output() {
        assert_eq!(
            expected_bcrypt_output(),
            "status=00000000 enabled=0 null_status=c000000d"
        );
    }

    #[test]
    fn version_probe_output_reports_missing_source_pointers() {
        assert_eq!(
            expected_version_output(),
            "null_srcdir=0x00010000\nnull_srcfilename=0x00010000"
        );
    }

    #[test]
    fn advapi32_probe_output_creates_a_missing_parent_key() {
        assert_eq!(expected_advapi32_output(), "create_nested=0\nopen_parent=0");
    }

    #[test]
    fn amstream_probe_uses_the_wine_audio_data_format_contract() {
        assert_eq!(
            expected_amstream_output(),
            "get_null=80004003\ndefault=00000000,1,1,11025,22050,2,16,0\nset_null=80004003\nset_non_pcm=80070057\nset_pcm=00000000\nupdated=00000000,1,2,44100,176400,4,16,0"
        );
    }

    #[test]
    fn probe_table_lists_the_probes_built_into_the_image() {
        let names: Vec<_> = PROBES.iter().map(|(name, _)| *name).collect();
        assert_eq!(
            names,
            [
                "shlwapi",
                "shell32",
                "dsound",
                "winhttp",
                "wininet",
                "bcrypt",
                "version",
                "advapi32",
                "amstream",
                "atlthunk",
                "cards",
                "cryptxml",
                "dataexchange",
                "dx8vb",
                "infosoft",
                "l3codecx_ax",
                "msident",
                "msvdsp",
                "mswsock",
                "nddeapi",
                "ntdsapi",
                "wevtapi",
                "wmvdecod",
            ]
        );
    }

    #[test]
    fn judge_accepts_output_that_matches_the_rust_side() {
        let output = sh_output("printf 'oracle_version=8.0\\nalpha=1\\nbeta=2\\n'");
        assert_eq!(judge("demo", "alpha=1\nbeta=2", &output), 0);
    }

    #[test]
    fn judge_rejects_output_that_differs_from_the_rust_side() {
        let output = sh_output("printf 'oracle_version=8.0\\nalpha=1\\n'");
        assert_eq!(judge("demo", "alpha=9", &output), 1);
    }

    #[test]
    fn judge_rejects_output_without_a_version_line() {
        let output = sh_output("printf 'alpha=1\\n'");
        assert_eq!(judge("demo", "alpha=1", &output), 1);
    }

    #[test]
    fn judge_rejects_a_failed_container_run() {
        let output = sh_output("printf 'oracle_version=8.0\\n'; exit 3");
        assert_eq!(judge("demo", "", &output), 1);
    }

    #[test]
    fn unknown_probe_is_a_usage_error() {
        assert_eq!(run_named("no-such-probe", &missing_runtime()), 2);
    }

    #[test]
    fn a_runtime_that_cannot_start_fails_the_probe() {
        assert_eq!(run_named("shlwapi", &missing_runtime()), 1);
    }

    #[test]
    fn a_runtime_whose_run_fails_fails_the_probe() {
        let runtime = Runtime::new("sh", DEFAULT_IMAGE);
        assert_eq!(run_named("shlwapi", &runtime), 1);
    }
}
