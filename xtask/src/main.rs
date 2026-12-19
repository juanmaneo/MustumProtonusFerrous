//! Developer automation for MPF, following the `xtask` pattern:
//! `cargo xtask <command>` runs this binary through the alias in `.cargo/config.toml`.
//!
//! Commands:
//!   compare <wine-subdir> <crate>   diff a reference Wine/Proton directory
//!                                   against an MPF port crate's `src/`
//!   compare-all [--watch SECONDS]   diff every mapped component (see
//!                                   coverage/mapping.txt) into
//!                                   target/compare/report.txt; --watch re-runs
//!                                   every SECONDS, for the continuous
//!                                   comparison of the dev container
//!   dlls                            inventory of the reference `dlls/`
//!                                   components with port status
//!   coverage                        run the tests under cargo-llvm-cov and fail
//!                                   unless every file is at 100% of regions,
//!                                   lines and functions
//!   version-dll [--target TARGET] [--build-std]
//!                                   build native Windows version.dll (default x64)
//!   acledit-dll [--target TARGET] [--build-std]
//!                                   build native Windows acledit.dll (default x64)
//!   fontsub-dll [--target TARGET] [--build-std]
//!                                   build native Windows fontsub.dll (default x64)
//!   dpnaddr-dll [--target TARGET]   build data-only Windows dpnaddr.dll (default x64)
//!   vga-dll [--target TARGET]       build data-only native-subsystem vga.dll (default x64)
//!   msimsg-dll [--target TARGET]    build resource-only Windows msimsg.dll (default x64)
//!   dmusic32-dll [--target TARGET] [--build-std]
//!                                   build native Windows dmusic32.dll (default x64)
//!   gameinput-dll [--target TARGET] [--build-std]
//!                                   build native Windows gameinput.dll (default x64)
//!   dsrole-dll [--target TARGET] [--build-std]
//!                                   build native Windows dsrole.dll (default x64)
//!   msvcp140_codecvt_ids-dll [--target TARGET] [--build-std]
//!                                   build native Windows msvcp140_codecvt_ids.dll
//!   bcryptprimitives-dll [--target TARGET] [--build-std]
//!                                   build native Windows bcryptprimitives.dll
//!   mferror-dll [--target TARGET]   build message-table-only Windows mferror.dll
//!   shdoclc-dll [--target TARGET]   build data-only resource Windows shdoclc.dll
//!   tzres-dll [--target TARGET]     build data-only resource Windows tzres.dll
//!   apisetschema-dll [--target TARGET]
//!                                   build data-only .apiset Windows apisetschema.dll
//!   wmilib-sys [--target TARGET] [--build-std]
//!                                   build native Windows wmilib.sys
//!   stdole32-tlb [--target TARGET] build data-only SLTG Windows stdole32.tlb
//!   mf3216-dll [--target TARGET] [--build-std]
//!                                   build native Windows mf3216.dll
//!   d3d8thk-dll [--target TARGET] [--build-std]
//!                                   build native Windows d3d8thk.dll
//!   d3dim-dll [--target TARGET] [--build-std]
//!                                   build native Windows d3dim.dll (i686 only)
//!   d3dim700-dll [--target TARGET] [--build-std]
//!                                   build native Windows d3dim700.dll (i686 only)
//!   initpki-dll [--target TARGET] [--build-std]
//!                                   build native Windows initpki.dll (x86/x64)
//!   twain_32-dll [--target TARGET]
//!                                   build native i386 data-only twain_32.dll forwarder
//!   d3d12core-dll [--target TARGET] [--build-std]
//!                                   build native Windows d3d12core.dll
//!   ksuser-dll [--target TARGET] [--build-std]
//!                                   build native Windows ksuser.dll
//!   wlanui-dll [--target TARGET] [--build-std]
//!                                   build native Windows wlanui.dll
//!   pwrshplugin-dll [--target TARGET] [--build-std]
//!                                   build native Windows pwrshplugin.dll
//!   xpsprint-dll [--target TARGET] [--build-std]
//!                                   build native Windows xpsprint.dll
//!   strmdll-dll [--target TARGET] [--build-std]
//!                                   build native Windows strmdll.dll
//!   winbio-dll [--target TARGET] [--build-std]
//!                                   build native Windows winbio.dll
//!   resutils-dll [--target TARGET] [--build-std]
//!                                   build native Windows resutils.dll
//!   regapi-dll [--target TARGET] [--build-std]
//!                                   build native Windows regapi.dll
//!   samlib-dll [--target TARGET] [--build-std]
//!                                   build native Windows samlib.dll
//!   npptools-dll [--target TARGET] [--build-std]
//!                                   build native Windows npptools.dll
//!   feclient-dll [--target TARGET] [--build-std]
//!                                   build native Windows feclient.dll
//!   utildll-dll [--target TARGET] [--build-std]
//!                                   build native Windows utildll.dll
//!   wmasf-dll [--target TARGET] [--build-std]
//!                                   build native Windows wmasf.dll
//!   dhcpcsvc6-dll [--target TARGET] [--build-std]
//!                                   build native Windows dhcpcsvc6.dll
//!   svrapi-dll [--target TARGET] [--build-std]
//!                                   build native Windows svrapi.dll
//!   msdelta-dll [--target TARGET] [--build-std]
//!                                   build native Windows msdelta.dll
//!   xpssvcs-dll [--target TARGET] [--build-std]
//!                                   build native Windows xpssvcs.dll

mod acledit_dll;
mod apisetschema_dll;
mod bcryptprimitives_dll;
mod compare_all;
mod coverage;
mod d3d12core_dll;
mod d3d8thk_dll;
mod d3dim700_dll;
mod d3dim_dll;
mod data_only_dll;
mod dhcpcsvc6_dll;
mod dlls;
mod dmusic32_dll;
mod dpnaddr_dll;
mod dsrole_dll;
mod feclient_dll;
mod fontsub_dll;
mod gameinput_dll;
mod initpki_dll;
mod json;
mod ksuser_dll;
mod mf3216_dll;
mod mferror_dll;
mod msdelta_dll;
mod msimsg_dll;
mod msvcp140_codecvt_ids_dll;
mod npptools_dll;
mod pwrshplugin_dll;
mod regapi_dll;
mod resutils_dll;
mod samlib_dll;
mod shdoclc_dll;
mod srclient_dll;
mod stdole32_tlb;
mod strmdll_dll;
mod svrapi_dll;
mod twain_32_dll;
mod tzres_dll;
mod utildll_dll;
mod version_dll;
mod vga_dll;
mod winbio_dll;
mod wlanui_dll;
mod wmasf_dll;
mod wmilib_sys;
mod xpsprint_dll;
mod xpssvcs_dll;

use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const USAGE: &str = "usage: cargo xtask <command>
  compare <wine-subdir> <crate>   diff a Wine/Proton dir against a port crate
      e.g. cargo xtask compare dlls/kernel32 mpf-kernel32
  compare-all [--watch SECONDS]   diff every mapped component into
                                  target/compare/report.txt; --watch re-runs
                                  every SECONDS (continuous, dev container)
  dlls                            inventory of the reference dlls/ components
                                  with port status
  coverage                        cargo-llvm-cov; fails unless every file is at
                                  100% of regions, lines and functions
  version-dll [--target TARGET] [--build-std]
                                  build native Windows version.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/version-runtime/version.dll
                                  i686: target/version-runtime/i686/version.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)
  acledit-dll [--target TARGET] [--build-std]
                                  build native Windows acledit.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/acledit-runtime/acledit.dll
                                  i686: target/acledit-runtime/i686/acledit.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)
  fontsub-dll [--target TARGET] [--build-std]
                                  build native Windows fontsub.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/fontsub-runtime/fontsub.dll
                                  i686: target/fontsub-runtime/i686/fontsub.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)
  dmusic32-dll [--target TARGET] [--build-std]
                                  build native Windows dmusic32.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/dmusic32-runtime/dmusic32.dll
                                  i686: target/dmusic32-runtime/i686/dmusic32.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)
  gameinput-dll [--target TARGET] [--build-std]
                                  build native Windows gameinput.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/gameinput-runtime/gameinput.dll
                                  i686: target/gameinput-runtime/i686/gameinput.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)
  dsrole-dll [--target TARGET] [--build-std]
                                  build native Windows dsrole.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/dsrole-runtime/dsrole.dll
                                  i686: target/dsrole-runtime/i686/dsrole.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)
  msvcp140_codecvt_ids-dll [--target TARGET] [--build-std]
                                  build native Windows msvcp140_codecvt_ids.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/msvcp140_codecvt_ids-runtime/msvcp140_codecvt_ids.dll
                                  i686: target/msvcp140_codecvt_ids-runtime/i686/msvcp140_codecvt_ids.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)
  bcryptprimitives-dll [--target TARGET] [--build-std]
                                  build native Windows bcryptprimitives.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/bcryptprimitives-runtime/bcryptprimitives.dll
                                  i686: target/bcryptprimitives-runtime/i686/bcryptprimitives.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)
  dpnaddr-dll [--target TARGET]    build data-only Windows dpnaddr.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/dpnaddr-runtime/dpnaddr.dll
                                  i686: target/dpnaddr-runtime/i686/dpnaddr.dll
  vga-dll [--target TARGET]        build data-only native-subsystem vga.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/vga-runtime/vga.dll
                                  i686: target/vga-runtime/i686/vga.dll
                                  no Rust DLL code; --build-std is not applicable
  msimsg-dll [--target TARGET]     build resource-only Windows msimsg.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/msimsg-runtime/msimsg.dll
                                  i686: target/msimsg-runtime/i686/msimsg.dll
                                  no Rust DLL code; --build-std is not applicable
  mferror-dll [--target TARGET]    build message-table-only Windows mferror.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/mferror-runtime/mferror.dll
                                  i686: target/mferror-runtime/i686/mferror.dll
                                  no Rust DLL code; --build-std is not applicable
  shdoclc-dll [--target TARGET]    build data-only resource Windows shdoclc.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/shdoclc-runtime/shdoclc.dll
                                  i686: target/shdoclc-runtime/i686/shdoclc.dll
                                  no Rust DLL code; --build-std is not applicable
  tzres-dll [--target TARGET]      build data-only resource Windows tzres.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/tzres-runtime/tzres.dll
                                  i686: target/tzres-runtime/i686/tzres.dll
                                  no Rust DLL code; --build-std is not applicable
  apisetschema-dll [--target TARGET]
                                  build data-only .apiset Windows apisetschema.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/apisetschema-runtime/apisetschema.dll
                                  i686: target/apisetschema-runtime/i686/apisetschema.dll
                                  no Rust DLL code; --build-std is not applicable
  wmilib-sys [--target TARGET] [--build-std]
                                  build native Windows wmilib.sys (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/wmilib-runtime/wmilib.sys
                                  i686: target/wmilib-runtime/i686/wmilib.sys
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)

  stdole32-tlb [--target TARGET]   build data-only SLTG Windows stdole32.tlb (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/stdole32-runtime/stdole32.tlb
                                  i686: target/stdole32-runtime/i686/stdole32.tlb
                                  no Rust DLL code; --build-std is not applicable

  mf3216-dll [--target TARGET] [--build-std]
                                  build native Windows mf3216.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/mf3216-runtime/mf3216.dll
                                  i686: target/mf3216-runtime/i686/mf3216.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)

  d3d8thk-dll [--target TARGET] [--build-std]
                                  build native Windows d3d8thk.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/d3d8thk-runtime/d3d8thk.dll
                                  i686: target/d3d8thk-runtime/i686/d3d8thk.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)

  d3dim-dll [--target TARGET] [--build-std]
                                  build native Windows d3dim.dll (default i686)
                                  TARGET: i686-pc-windows-gnu only
                                  output: target/d3dim-runtime/i686/d3dim.dll
                                  --build-std: rebuild core offline from installed
                                  Rust sources (explicit opt-in)

  d3dim700-dll [--target TARGET] [--build-std]
                                  build native Windows d3dim700.dll (i686 only)
                                  TARGET: i686-pc-windows-gnu only
                                  output: target/d3dim700-runtime/i686/d3dim700.dll
                                  --build-std: rebuild core offline from installed
                                  Rust sources (explicit opt-in)

  initpki-dll [--target TARGET] [--build-std]
                                  build native Windows initpki.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/initpki-runtime/initpki.dll
                                  i686: target/initpki-runtime/i686/initpki.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)

  srclient-dll [--target TARGET] [--build-std]
                                  build native Windows srclient.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/srclient-runtime/srclient.dll
                                  i686: target/srclient-runtime/i686/srclient.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)

  twain_32-dll [--target TARGET]   build native i386 data-only forwarder
                                  TARGET: i686-pc-windows-gnu only
                                  output: target/twain_32-runtime/i686/twain_32.dll
                                  no Rust DLL code; --build-std is not applicable

  d3d12core-dll [--target TARGET] [--build-std]
                                  build native Windows d3d12core.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/d3d12core-runtime/d3d12core.dll
                                  i686: target/d3d12core-runtime/i686/d3d12core.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)

  ksuser-dll [--target TARGET] [--build-std]
                                  build native Windows ksuser.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/ksuser-runtime/ksuser.dll
                                  i686: target/ksuser-runtime/i686/ksuser.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)

  wlanui-dll [--target TARGET] [--build-std]
                                  build native Windows wlanui.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/wlanui-runtime/wlanui.dll
                                  i686: target/wlanui-runtime/i686/wlanui.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)

  pwrshplugin-dll [--target TARGET] [--build-std]
                                  build native Windows pwrshplugin.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/pwrshplugin-runtime/pwrshplugin.dll
                                  i686: target/pwrshplugin-runtime/i686/pwrshplugin.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)

  xpsprint-dll [--target TARGET] [--build-std]
                                  build native Windows xpsprint.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/xpsprint-runtime/xpsprint.dll
                                  i686: target/xpsprint-runtime/i686/xpsprint.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)

  strmdll-dll [--target TARGET] [--build-std]
                                  build native Windows strmdll.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/strmdll-runtime/strmdll.dll
                                  i686: target/strmdll-runtime/i686/strmdll.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)

  winbio-dll [--target TARGET] [--build-std]
                                  build native Windows winbio.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/winbio-runtime/winbio.dll
                                  i686: target/winbio-runtime/i686/winbio.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)

  resutils-dll [--target TARGET] [--build-std]
                                  build native Windows resutils.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/resutils-runtime/resutils.dll
                                  i686: target/resutils-runtime/i686/resutils.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)

  regapi-dll [--target TARGET] [--build-std]
                                  build native Windows regapi.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/regapi-runtime/regapi.dll
                                  i686: target/regapi-runtime/i686/regapi.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)

  samlib-dll [--target TARGET] [--build-std]
                                  build native Windows samlib.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/samlib-runtime/samlib.dll
                                  i686: target/samlib-runtime/i686/samlib.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)

  npptools-dll [--target TARGET] [--build-std]
                                  build native Windows npptools.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/npptools-runtime/npptools.dll
                                  i686: target/npptools-runtime/i686/npptools.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)

  feclient-dll [--target TARGET] [--build-std]
                                  build native Windows feclient.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/feclient-runtime/feclient.dll
                                  i686: target/feclient-runtime/i686/feclient.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)

  utildll-dll [--target TARGET] [--build-std]
                                  build native Windows utildll.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/utildll-runtime/utildll.dll
                                  i686: target/utildll-runtime/i686/utildll.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)

  wmasf-dll [--target TARGET] [--build-std]
                                  build native Windows wmasf.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/wmasf-runtime/wmasf.dll
                                  i686: target/wmasf-runtime/i686/wmasf.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)

  dhcpcsvc6-dll [--target TARGET] [--build-std]
                                  build native Windows dhcpcsvc6.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/dhcpcsvc6-runtime/dhcpcsvc6.dll
                                  i686: target/dhcpcsvc6-runtime/i686/dhcpcsvc6.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)

  svrapi-dll [--target TARGET] [--build-std]
                                  build native Windows svrapi.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/svrapi-runtime/svrapi.dll
                                  i686: target/svrapi-runtime/i686/svrapi.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)

  msdelta-dll [--target TARGET] [--build-std]
                                  build native Windows msdelta.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/msdelta-runtime/msdelta.dll
                                  i686: target/msdelta-runtime/i686/msdelta.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)

  xpssvcs-dll [--target TARGET] [--build-std]
                                  build native Windows xpssvcs.dll (default x64)
                                  TARGET: x86_64-pc-windows-gnu or i686-pc-windows-gnu
                                  x64: target/xpssvcs-runtime/xpssvcs.dll
                                  i686: target/xpssvcs-runtime/i686/xpssvcs.dll
                                  --build-std: i686 only; rebuild core offline
                                  from installed Rust sources (explicit opt-in)

env: MPF_REFS overrides the reference root (default: <project>/../repos)";

/// Test helpers shared by the unit tests of every module.
#[cfg(test)]
pub(crate) mod testing {
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    /// A fresh temporary directory, removed on drop.
    pub(crate) struct TempDir(pub PathBuf);

    impl TempDir {
        pub(crate) fn new() -> Self {
            let id = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!("mpf-xtask-{id}"));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    execute(parse(&args), "cargo")
}

/// Parsed command line. Kept separate from execution so every arm can be
/// tested without spawning processes.
#[derive(Debug, PartialEq, Eq)]
enum Action {
    Compare { wine_dir: String, krate: String },
    CompareAll { watch: Option<u64> },
    Dlls,
    Coverage,
    VersionDll,
    VersionDllWithOptions(version_dll::BuildOptions),
    AcleditDll(acledit_dll::BuildOptions),
    FontsubDll(fontsub_dll::BuildOptions),
    Dmusic32Dll(dmusic32_dll::BuildOptions),
    GameinputDll(gameinput_dll::BuildOptions),
    DpnaddrDll(dpnaddr_dll::BuildOptions),
    DsroleDll(dsrole_dll::BuildOptions),
    VgaDll(vga_dll::BuildOptions),
    MsimsgDll(msimsg_dll::BuildOptions),
    Msvcp140CodecvtIdsDll(msvcp140_codecvt_ids_dll::BuildOptions),
    BcryptprimitivesDll(bcryptprimitives_dll::BuildOptions),
    MferrorDll(mferror_dll::BuildOptions),
    ShdoclcDll(shdoclc_dll::BuildOptions),
    TzresDll(tzres_dll::BuildOptions),
    ApisetschemaDll(apisetschema_dll::BuildOptions),
    WmilibSys(wmilib_sys::BuildOptions),
    Stdole32Tlb(stdole32_tlb::BuildOptions),
    Mf3216Dll(mf3216_dll::BuildOptions),
    D3d12coreDll(d3d12core_dll::BuildOptions),
    D3d8thkDll(d3d8thk_dll::BuildOptions),
    D3dimDll(d3dim_dll::BuildOptions),
    D3dim700Dll(d3dim700_dll::BuildOptions),
    InitpkiDll(initpki_dll::BuildOptions),
    SrclientDll(srclient_dll::BuildOptions),
    Twain32Dll(data_only_dll::BuildOptions),
    KsuserDll(ksuser_dll::BuildOptions),
    WlanuiDll(wlanui_dll::BuildOptions),
    XpssvcsDll(xpssvcs_dll::BuildOptions),
    MsdeltaDll(msdelta_dll::BuildOptions),
    SvrapiDll(svrapi_dll::BuildOptions),
    Dhcpcsvc6Dll(dhcpcsvc6_dll::BuildOptions),
    WmasfDll(wmasf_dll::BuildOptions),
    UtildllDll(utildll_dll::BuildOptions),
    FeclientDll(feclient_dll::BuildOptions),
    NpptoolsDll(npptools_dll::BuildOptions),
    SamlibDll(samlib_dll::BuildOptions),
    RegapiDll(regapi_dll::BuildOptions),
    ResutilsDll(resutils_dll::BuildOptions),
    WinbioDll(winbio_dll::BuildOptions),
    StrmdllDll(strmdll_dll::BuildOptions),
    PwrshpluginDll(pwrshplugin_dll::BuildOptions),
    XpsprintDll(xpsprint_dll::BuildOptions),
    Help,
    Usage,
}

fn parse(args: &[String]) -> Action {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["compare", wine_dir, krate] => Action::Compare {
            wine_dir: wine_dir.to_string(),
            krate: krate.to_string(),
        },
        ["compare-all"] => Action::CompareAll { watch: None },
        ["compare-all", "--watch", secs] => match secs.parse::<u64>() {
            Ok(secs) => Action::CompareAll { watch: Some(secs) },
            Err(_) => Action::Usage,
        },
        ["dlls"] => Action::Dlls,
        ["coverage"] => Action::Coverage,
        ["version-dll"] => Action::VersionDll,
        ["version-dll", options @ ..] => match version_dll::parse_options(options) {
            Ok(options) => Action::VersionDllWithOptions(options),
            Err(_) => Action::Usage,
        },
        ["acledit-dll", options @ ..] => match acledit_dll::parse_options(options) {
            Ok(options) => Action::AcleditDll(options),
            Err(_) => Action::Usage,
        },
        ["fontsub-dll", options @ ..] => match fontsub_dll::parse_options(options) {
            Ok(options) => Action::FontsubDll(options),
            Err(_) => Action::Usage,
        },
        ["dmusic32-dll", options @ ..] => match dmusic32_dll::parse_options(options) {
            Ok(options) => Action::Dmusic32Dll(options),
            Err(_) => Action::Usage,
        },
        ["gameinput-dll", options @ ..] => match gameinput_dll::parse_options(options) {
            Ok(options) => Action::GameinputDll(options),
            Err(_) => Action::Usage,
        },
        ["dpnaddr-dll", options @ ..] => match dpnaddr_dll::parse_options(options) {
            Ok(options) => Action::DpnaddrDll(options),
            Err(_) => Action::Usage,
        },
        ["msimsg-dll", options @ ..] => match msimsg_dll::parse_options(options) {
            Ok(options) => Action::MsimsgDll(options),
            Err(_) => Action::Usage,
        },
        ["vga-dll", options @ ..] => match vga_dll::parse_options(options) {
            Ok(options) => Action::VgaDll(options),
            Err(_) => Action::Usage,
        },
        ["dsrole-dll", options @ ..] => match dsrole_dll::parse_options(options) {
            Ok(options) => Action::DsroleDll(options),
            Err(_) => Action::Usage,
        },
        ["msvcp140_codecvt_ids-dll", options @ ..] => {
            match msvcp140_codecvt_ids_dll::parse_options(options) {
                Ok(options) => Action::Msvcp140CodecvtIdsDll(options),
                Err(_) => Action::Usage,
            }
        }
        ["bcryptprimitives-dll", options @ ..] => {
            match bcryptprimitives_dll::parse_options(options) {
                Ok(options) => Action::BcryptprimitivesDll(options),
                Err(_) => Action::Usage,
            }
        }
        ["mferror-dll", options @ ..] => match mferror_dll::parse_options(options) {
            Ok(options) => Action::MferrorDll(options),
            Err(_) => Action::Usage,
        },
        ["shdoclc-dll", options @ ..] => match shdoclc_dll::parse_options(options) {
            Ok(options) => Action::ShdoclcDll(options),
            Err(_) => Action::Usage,
        },
        ["tzres-dll", options @ ..] => match tzres_dll::parse_options(options) {
            Ok(options) => Action::TzresDll(options),
            Err(_) => Action::Usage,
        },
        ["apisetschema-dll", options @ ..] => match apisetschema_dll::parse_options(options) {
            Ok(options) => Action::ApisetschemaDll(options),
            Err(_) => Action::Usage,
        },
        ["wmilib-sys", options @ ..] => match wmilib_sys::parse_options(options) {
            Ok(options) => Action::WmilibSys(options),
            Err(_) => Action::Usage,
        },
        ["stdole32-tlb", options @ ..] => match stdole32_tlb::parse_options(options) {
            Ok(options) => Action::Stdole32Tlb(options),
            Err(_) => Action::Usage,
        },
        ["mf3216-dll", options @ ..] => match mf3216_dll::parse_options(options) {
            Ok(options) => Action::Mf3216Dll(options),
            Err(_) => Action::Usage,
        },
        ["d3d12core-dll", options @ ..] => match d3d12core_dll::parse_options(options) {
            Ok(options) => Action::D3d12coreDll(options),
            Err(_) => Action::Usage,
        },
        ["d3d8thk-dll", options @ ..] => match d3d8thk_dll::parse_options(options) {
            Ok(options) => Action::D3d8thkDll(options),
            Err(_) => Action::Usage,
        },
        ["d3dim-dll", options @ ..] => match d3dim_dll::parse_options(options) {
            Ok(options) => Action::D3dimDll(options),
            Err(_) => Action::Usage,
        },
        ["d3dim700-dll", options @ ..] => match d3dim700_dll::parse_options(options) {
            Ok(options) => Action::D3dim700Dll(options),
            Err(_) => Action::Usage,
        },
        ["initpki-dll", options @ ..] => match initpki_dll::parse_options(options) {
            Ok(options) => Action::InitpkiDll(options),
            Err(_) => Action::Usage,
        },
        ["srclient-dll", options @ ..] => match srclient_dll::parse_options(options) {
            Ok(options) => Action::SrclientDll(options),
            Err(_) => Action::Usage,
        },
        ["twain_32-dll", options @ ..] => match twain_32_dll::parse_options(options) {
            Ok(options) => Action::Twain32Dll(options),
            Err(_) => Action::Usage,
        },
        ["ksuser-dll", options @ ..] => match ksuser_dll::parse_options(options) {
            Ok(options) => Action::KsuserDll(options),
            Err(_) => Action::Usage,
        },
        ["wlanui-dll", options @ ..] => match wlanui_dll::parse_options(options) {
            Ok(options) => Action::WlanuiDll(options),
            Err(_) => Action::Usage,
        },
        ["pwrshplugin-dll", options @ ..] => match pwrshplugin_dll::parse_options(options) {
            Ok(options) => Action::PwrshpluginDll(options),
            Err(_) => Action::Usage,
        },
        ["xpsprint-dll", options @ ..] => match xpsprint_dll::parse_options(options) {
            Ok(options) => Action::XpsprintDll(options),
            Err(_) => Action::Usage,
        },
        ["strmdll-dll", options @ ..] => match strmdll_dll::parse_options(options) {
            Ok(options) => Action::StrmdllDll(options),
            Err(_) => Action::Usage,
        },
        ["winbio-dll", options @ ..] => match winbio_dll::parse_options(options) {
            Ok(options) => Action::WinbioDll(options),
            Err(_) => Action::Usage,
        },
        ["resutils-dll", options @ ..] => match resutils_dll::parse_options(options) {
            Ok(options) => Action::ResutilsDll(options),
            Err(_) => Action::Usage,
        },
        ["regapi-dll", options @ ..] => match regapi_dll::parse_options(options) {
            Ok(options) => Action::RegapiDll(options),
            Err(_) => Action::Usage,
        },
        ["samlib-dll", options @ ..] => match samlib_dll::parse_options(options) {
            Ok(options) => Action::SamlibDll(options),
            Err(_) => Action::Usage,
        },
        ["npptools-dll", options @ ..] => match npptools_dll::parse_options(options) {
            Ok(options) => Action::NpptoolsDll(options),
            Err(_) => Action::Usage,
        },
        ["feclient-dll", options @ ..] => match feclient_dll::parse_options(options) {
            Ok(options) => Action::FeclientDll(options),
            Err(_) => Action::Usage,
        },
        ["utildll-dll", options @ ..] => match utildll_dll::parse_options(options) {
            Ok(options) => Action::UtildllDll(options),
            Err(_) => Action::Usage,
        },
        ["wmasf-dll", options @ ..] => match wmasf_dll::parse_options(options) {
            Ok(options) => Action::WmasfDll(options),
            Err(_) => Action::Usage,
        },
        ["dhcpcsvc6-dll", options @ ..] => match dhcpcsvc6_dll::parse_options(options) {
            Ok(options) => Action::Dhcpcsvc6Dll(options),
            Err(_) => Action::Usage,
        },
        ["svrapi-dll", options @ ..] => match svrapi_dll::parse_options(options) {
            Ok(options) => Action::SvrapiDll(options),
            Err(_) => Action::Usage,
        },
        ["msdelta-dll", options @ ..] => match msdelta_dll::parse_options(options) {
            Ok(options) => Action::MsdeltaDll(options),
            Err(_) => Action::Usage,
        },
        ["xpssvcs-dll", options @ ..] => match xpssvcs_dll::parse_options(options) {
            Ok(options) => Action::XpssvcsDll(options),
            Err(_) => Action::Usage,
        },
        ["-h" | "--help"] | [] => Action::Help,
        _ => Action::Usage,
    }
}

fn execute(action: Action, cargo: &str) -> ExitCode {
    execute_with_refs(action, cargo, env::var_os("MPF_REFS"))
}

/// `execute` with the reference root injectable, so the Phase 5 commands can
/// be exercised in unit tests without touching the process environment.
fn execute_with_refs(action: Action, cargo: &str, refs: Option<OsString>) -> ExitCode {
    match action {
        Action::Compare { wine_dir, krate } => compare(&wine_dir, &krate),
        Action::CompareAll { watch } => {
            let root = project_root();
            let refs = refs_root(&root, refs);
            compare_all::run(&root, &refs, watch, "diff")
        }
        Action::Dlls => {
            let root = project_root();
            let refs = refs_root(&root, refs);
            dlls::run(&root, &refs)
        }
        Action::Coverage => coverage::run_coverage_with(cargo),
        Action::VersionDll => report_dll(version_dll::build(&project_root(), cargo)),
        Action::VersionDllWithOptions(options) => report_dll(version_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::AcleditDll(options) => report_dll(acledit_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::FontsubDll(options) => report_dll(fontsub_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::Dmusic32Dll(options) => report_dll(dmusic32_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::GameinputDll(options) => report_dll(gameinput_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::DpnaddrDll(options) => {
            report_dll(dpnaddr_dll::build_with_options(&project_root(), options))
        }
        Action::VgaDll(options) => {
            report_dll(vga_dll::build_with_options(&project_root(), options))
        }
        Action::MsimsgDll(options) => {
            report_dll(msimsg_dll::build_with_options(&project_root(), options))
        }
        Action::DsroleDll(options) => report_dll(dsrole_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::Msvcp140CodecvtIdsDll(options) => report_dll(
            msvcp140_codecvt_ids_dll::build_with_options(&project_root(), cargo, options),
        ),
        Action::BcryptprimitivesDll(options) => report_dll(
            bcryptprimitives_dll::build_with_options(&project_root(), cargo, options),
        ),
        Action::MferrorDll(options) => {
            report_dll(mferror_dll::build_with_options(&project_root(), options))
        }
        Action::ShdoclcDll(options) => {
            report_dll(shdoclc_dll::build_with_options(&project_root(), options))
        }
        Action::TzresDll(options) => {
            report_dll(tzres_dll::build_with_options(&project_root(), options))
        }
        Action::ApisetschemaDll(options) => report_dll(apisetschema_dll::build_with_options(
            &project_root(),
            options,
        )),
        Action::WmilibSys(options) => report_dll(wmilib_sys::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::Stdole32Tlb(options) => {
            report_dll(stdole32_tlb::build_with_options(&project_root(), options))
        }
        Action::Mf3216Dll(options) => report_dll(mf3216_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::D3d12coreDll(options) => report_dll(d3d12core_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::D3d8thkDll(options) => report_dll(d3d8thk_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::D3dimDll(options) => report_dll(d3dim_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::D3dim700Dll(options) => report_dll(d3dim700_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::InitpkiDll(options) => report_dll(initpki_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::SrclientDll(options) => report_dll(srclient_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::Twain32Dll(options) => {
            report_dll(twain_32_dll::build_with_options(&project_root(), options))
        }
        Action::KsuserDll(options) => report_dll(ksuser_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::WlanuiDll(options) => report_dll(wlanui_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::PwrshpluginDll(options) => report_dll(pwrshplugin_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::XpsprintDll(options) => report_dll(xpsprint_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::StrmdllDll(options) => report_dll(strmdll_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::WinbioDll(options) => report_dll(winbio_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::ResutilsDll(options) => report_dll(resutils_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::RegapiDll(options) => report_dll(regapi_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::SamlibDll(options) => report_dll(samlib_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::NpptoolsDll(options) => report_dll(npptools_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::FeclientDll(options) => report_dll(feclient_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::UtildllDll(options) => report_dll(utildll_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::WmasfDll(options) => report_dll(wmasf_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::Dhcpcsvc6Dll(options) => report_dll(dhcpcsvc6_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::SvrapiDll(options) => report_dll(svrapi_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::MsdeltaDll(options) => report_dll(msdelta_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::XpssvcsDll(options) => report_dll(xpssvcs_dll::build_with_options(
            &project_root(),
            cargo,
            options,
        )),
        Action::Help => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Action::Usage => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn report_dll(result: Result<PathBuf, String>) -> ExitCode {
    match result {
        Ok(path) => {
            println!("built {}", path.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn project_root() -> PathBuf {
    // xtask/ sits directly under the project root.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask has a parent directory")
        .to_path_buf()
}

fn compare(wine_dir: &str, krate: &str) -> ExitCode {
    let root = project_root();
    let refs = refs_root(&root, env::var_os("MPF_REFS"));
    compare_at(&root, &refs, wine_dir, krate, "diff")
}

fn refs_root(root: &Path, override_dir: Option<OsString>) -> PathBuf {
    override_dir
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("..").join("repos"))
}

fn compare_at(root: &Path, refs: &Path, wine_dir: &str, krate: &str, diff: &str) -> ExitCode {
    let reference = refs.join("wine").join(wine_dir);
    let port = root.join("crates").join(krate).join("src");

    println!("== reference: {}", reference.display());
    println!("== port:      {}", port.display());

    // Like the old script (`diff ... || true`), differences are not a failure:
    // only a diff that could not run at all is reported as an error.
    match Command::new(diff)
        .arg("-ru")
        .arg(&reference)
        .arg(&port)
        .status()
    {
        Ok(status) if status.code().is_some_and(|c| c <= 1) => ExitCode::SUCCESS,
        Ok(status) => {
            eprintln!("error: diff exited with {status}");
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("error: failed to run `diff`: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    #[test]
    fn msimsg_command_parses_targets_and_is_in_help() {
        let action = |options: &[&str]| {
            let args: Vec<String> = std::iter::once("msimsg-dll")
                .chain(options.iter().copied())
                .map(str::to_owned)
                .collect();
            parse(&args)
        };
        assert_eq!(action(&[]), Action::MsimsgDll(Default::default()));
        for (triple, target) in [
            ("x86_64-pc-windows-gnu", msimsg_dll::Target::X86_64),
            ("i686-pc-windows-gnu", msimsg_dll::Target::I686),
        ] {
            assert_eq!(
                action(&["--target", triple]),
                Action::MsimsgDll(msimsg_dll::BuildOptions {
                    target,
                    build_std: false,
                })
            );
            assert_eq!(action(&["--target", triple, "--build-std"]), Action::Usage);
        }
        for options in [
            vec!["--build-std"],
            vec!["--target"],
            vec!["--target", "bad"],
            vec![
                "--target",
                "i686-pc-windows-gnu",
                "--target",
                "i686-pc-windows-gnu",
            ],
            vec!["--help"],
            vec!["extra"],
        ] {
            assert_eq!(action(&options), Action::Usage, "{options:?}");
        }
        for text in [
            "msimsg-dll",
            "target/msimsg-runtime/msimsg.dll",
            "target/msimsg-runtime/i686/msimsg.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn vga_command_parses_targets_and_is_in_help() {
        let parse_vga = |options: &[&str]| {
            let args: Vec<String> = std::iter::once("vga-dll")
                .chain(options.iter().copied())
                .map(str::to_owned)
                .collect();
            parse(&args)
        };
        assert_eq!(parse_vga(&[]), Action::VgaDll(Default::default()));
        for (triple, target) in [
            ("x86_64-pc-windows-gnu", vga_dll::Target::X86_64),
            ("i686-pc-windows-gnu", vga_dll::Target::I686),
        ] {
            assert_eq!(
                parse_vga(&["--target", triple]),
                Action::VgaDll(vga_dll::BuildOptions {
                    target,
                    build_std: false
                })
            );
            assert_eq!(
                parse_vga(&["--target", triple, "--build-std"]),
                Action::Usage
            );
        }
        for options in [
            vec!["--build-std"],
            vec!["--target"],
            vec!["--target", "bad"],
            vec![
                "--target",
                "i686-pc-windows-gnu",
                "--target",
                "i686-pc-windows-gnu",
            ],
            vec!["--help"],
            vec!["extra"],
        ] {
            assert_eq!(parse_vga(&options), Action::Usage, "{options:?}");
        }
        for text in [
            "vga-dll",
            "target/vga-runtime/vga.dll",
            "target/vga-runtime/i686/vga.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn gameinput_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["gameinput-dll"])),
            Action::GameinputDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                "gameinput-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::GameinputDll(gameinput_dll::BuildOptions {
                target: gameinput_dll::Target::I686,
                build_std: true
            })
        );
        assert_eq!(
            parse(&args(&["gameinput-dll", "--build-std"])),
            Action::Usage
        );
        assert_eq!(
            parse(&args(&["gameinput-dll", "--target", "bad"])),
            Action::Usage
        );
        assert!(USAGE.contains("gameinput-dll"));
    }

    #[test]
    fn mferror_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        let command = "mferror-dll";
        assert_eq!(
            parse(&args(&[command])),
            Action::MferrorDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[command, "--target", "i686-pc-windows-gnu"])),
            Action::MferrorDll(mferror_dll::BuildOptions {
                target: mferror_dll::Target::I686,
                build_std: false
            })
        );
        assert_eq!(parse(&args(&[command, "--build-std"])), Action::Usage);
        assert_eq!(parse(&args(&[command, "--target", "bad"])), Action::Usage);
        for text in [
            command,
            "target/mferror-runtime/mferror.dll",
            "target/mferror-runtime/i686/mferror.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn shdoclc_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        let command = "shdoclc-dll";
        assert_eq!(
            parse(&args(&[command])),
            Action::ShdoclcDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[command, "--target", "i686-pc-windows-gnu"])),
            Action::ShdoclcDll(shdoclc_dll::BuildOptions {
                target: data_only_dll::Target::I686,
                build_std: false
            })
        );
        assert_eq!(parse(&args(&[command, "--build-std"])), Action::Usage);
        assert_eq!(parse(&args(&[command, "--target", "bad"])), Action::Usage);
        for text in [
            command,
            "target/shdoclc-runtime/shdoclc.dll",
            "target/shdoclc-runtime/i686/shdoclc.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn tzres_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        let command = "tzres-dll";
        assert_eq!(
            parse(&args(&[command])),
            Action::TzresDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[command, "--target", "i686-pc-windows-gnu"])),
            Action::TzresDll(tzres_dll::BuildOptions {
                target: data_only_dll::Target::I686,
                build_std: false
            })
        );
        assert_eq!(parse(&args(&[command, "--build-std"])), Action::Usage);
        assert_eq!(parse(&args(&[command, "--target", "bad"])), Action::Usage);
        for text in [
            command,
            "target/tzres-runtime/tzres.dll",
            "target/tzres-runtime/i686/tzres.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn d3d8thk_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["d3d8thk-dll"])),
            Action::D3d8thkDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                "d3d8thk-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::D3d8thkDll(d3d8thk_dll::BuildOptions {
                target: d3d8thk_dll::Target::I686,
                build_std: true,
            })
        );
        for options in [
            vec!["d3d8thk-dll", "--build-std"],
            vec!["d3d8thk-dll", "--target", "bad"],
            vec!["d3d8thk-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "d3d8thk-dll",
            "target/d3d8thk-runtime/d3d8thk.dll",
            "target/d3d8thk-runtime/i686/d3d8thk.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn d3dim_command_is_i686_only_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["d3dim-dll"])),
            Action::D3dimDll(Default::default())
        );
        for options in [
            vec!["d3dim-dll", "--target", "i686-pc-windows-gnu"],
            vec!["d3dim-dll", "--build-std"],
            vec![
                "d3dim-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std",
            ],
        ] {
            let expected = d3dim_dll::BuildOptions {
                target: d3dim_dll::Target::I686,
                build_std: options.contains(&"--build-std"),
            };
            assert_eq!(parse(&args(&options)), Action::D3dimDll(expected));
        }
        for options in [
            vec!["d3dim-dll", "--target", "x86_64-pc-windows-gnu"],
            vec!["d3dim-dll", "--target", "bad"],
            vec!["d3dim-dll", "--target"],
            vec!["d3dim-dll", "--build-std", "--build-std"],
            vec!["d3dim-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "d3dim-dll",
            "i686-pc-windows-gnu only",
            "target/d3dim-runtime/i686/d3dim.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn d3dim700_command_is_i686_only_and_is_in_help() {
        let args = |values: &[&str]| -> Vec<String> {
            values.iter().map(|value| value.to_string()).collect()
        };
        assert_eq!(
            parse(&args(&["d3dim700-dll"])),
            Action::D3dim700Dll(Default::default())
        );
        for options in [
            vec!["d3dim700-dll", "--target", "i686-pc-windows-gnu"],
            vec!["d3dim700-dll", "--build-std"],
            vec![
                "d3dim700-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std",
            ],
        ] {
            let expected = d3dim700_dll::BuildOptions {
                target: d3dim700_dll::Target::I686,
                build_std: options.contains(&"--build-std"),
            };
            assert_eq!(parse(&args(&options)), Action::D3dim700Dll(expected));
        }
        for options in [
            vec!["d3dim700-dll", "--target", "x86_64-pc-windows-gnu"],
            vec!["d3dim700-dll", "--target", "bad"],
            vec!["d3dim700-dll", "--target"],
            vec!["d3dim700-dll", "--build-std", "--build-std"],
            vec!["d3dim700-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "d3dim700-dll",
            "i686-pc-windows-gnu only",
            "target/d3dim700-runtime/i686/d3dim700.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn twain_32_command_is_i686_only_and_in_help() {
        let args = |values: &[&str]| -> Vec<String> {
            values.iter().map(|value| value.to_string()).collect()
        };
        assert_eq!(
            parse(&args(&["twain_32-dll"])),
            Action::Twain32Dll(data_only_dll::BuildOptions {
                target: data_only_dll::Target::I686,
                build_std: false,
            })
        );
        assert_eq!(
            parse(&args(&["twain_32-dll", "--target", "i686-pc-windows-gnu"])),
            Action::Twain32Dll(data_only_dll::BuildOptions {
                target: data_only_dll::Target::I686,
                build_std: false,
            })
        );
        for options in [
            vec!["twain_32-dll", "--target", "x86_64-pc-windows-gnu"],
            vec!["twain_32-dll", "--target", "bad"],
            vec!["twain_32-dll", "--target"],
            vec!["twain_32-dll", "--build-std"],
            vec!["twain_32-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "twain_32-dll",
            "i686-pc-windows-gnu only",
            "target/twain_32-runtime/i686/twain_32.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn initpki_command_parses_targets_and_is_in_help() {
        let args = |values: &[&str]| -> Vec<String> {
            values.iter().map(|value| value.to_string()).collect()
        };
        assert_eq!(
            parse(&args(&["initpki-dll"])),
            Action::InitpkiDll(Default::default())
        );
        for options in [
            vec!["initpki-dll", "--target", "x86_64-pc-windows-gnu"],
            vec!["initpki-dll", "--target", "i686-pc-windows-gnu"],
            vec![
                "initpki-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std",
            ],
        ] {
            let expected = initpki_dll::BuildOptions {
                target: if options.contains(&"i686-pc-windows-gnu") {
                    initpki_dll::Target::I686
                } else {
                    initpki_dll::Target::X86_64
                },
                build_std: options.contains(&"--build-std"),
            };
            assert_eq!(parse(&args(&options)), Action::InitpkiDll(expected));
        }
        for options in [
            vec!["initpki-dll", "--target", "bad"],
            vec!["initpki-dll", "--target"],
            vec![
                "initpki-dll",
                "--target",
                "x86_64-pc-windows-gnu",
                "--build-std",
            ],
            vec!["initpki-dll", "--build-std", "--build-std"],
            vec!["initpki-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "initpki-dll",
            "x86_64-pc-windows-gnu or i686-pc-windows-gnu",
            "target/initpki-runtime/i686/initpki.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn srclient_command_parses_targets_and_is_in_help() {
        let args = |values: &[&str]| -> Vec<String> {
            values.iter().map(|value| value.to_string()).collect()
        };
        assert_eq!(
            parse(&args(&["srclient-dll"])),
            Action::SrclientDll(Default::default())
        );
        for options in [
            vec!["srclient-dll", "--target", "x86_64-pc-windows-gnu"],
            vec!["srclient-dll", "--target", "i686-pc-windows-gnu"],
            vec![
                "srclient-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std",
            ],
        ] {
            let expected = srclient_dll::BuildOptions {
                target: if options.contains(&"i686-pc-windows-gnu") {
                    srclient_dll::Target::I686
                } else {
                    srclient_dll::Target::X86_64
                },
                build_std: options.contains(&"--build-std"),
            };
            assert_eq!(parse(&args(&options)), Action::SrclientDll(expected));
        }
        for options in [
            vec!["srclient-dll", "--target", "bad"],
            vec!["srclient-dll", "--target"],
            vec![
                "srclient-dll",
                "--target",
                "x86_64-pc-windows-gnu",
                "--build-std",
            ],
            vec!["srclient-dll", "--build-std", "--build-std"],
            vec!["srclient-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "srclient-dll",
            "x86_64-pc-windows-gnu or i686-pc-windows-gnu",
            "target/srclient-runtime/i686/srclient.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn pwrshplugin_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["pwrshplugin-dll"])),
            Action::PwrshpluginDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                "pwrshplugin-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::PwrshpluginDll(pwrshplugin_dll::BuildOptions {
                target: pwrshplugin_dll::Target::I686,
                build_std: true,
            })
        );
        for options in [
            vec!["pwrshplugin-dll", "--build-std"],
            vec!["pwrshplugin-dll", "--target", "bad"],
            vec!["pwrshplugin-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "pwrshplugin-dll",
            "target/pwrshplugin-runtime/pwrshplugin.dll",
            "target/pwrshplugin-runtime/i686/pwrshplugin.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn xpsprint_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["xpsprint-dll"])),
            Action::XpsprintDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                "xpsprint-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::XpsprintDll(xpsprint_dll::BuildOptions {
                target: xpsprint_dll::Target::I686,
                build_std: true,
            })
        );
        for options in [
            vec!["xpsprint-dll", "--build-std"],
            vec!["xpsprint-dll", "--target", "bad"],
            vec!["xpsprint-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "xpsprint-dll",
            "target/xpsprint-runtime/xpsprint.dll",
            "target/xpsprint-runtime/i686/xpsprint.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn strmdll_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["strmdll-dll"])),
            Action::StrmdllDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                "strmdll-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::StrmdllDll(strmdll_dll::BuildOptions {
                target: strmdll_dll::Target::I686,
                build_std: true,
            })
        );
        for options in [
            vec!["strmdll-dll", "--build-std"],
            vec!["strmdll-dll", "--target", "bad"],
            vec!["strmdll-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "strmdll-dll",
            "target/strmdll-runtime/strmdll.dll",
            "target/strmdll-runtime/i686/strmdll.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn winbio_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["winbio-dll"])),
            Action::WinbioDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                "winbio-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::WinbioDll(winbio_dll::BuildOptions {
                target: winbio_dll::Target::I686,
                build_std: true,
            })
        );
        for options in [
            vec!["winbio-dll", "--build-std"],
            vec!["winbio-dll", "--target", "bad"],
            vec!["winbio-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "winbio-dll",
            "target/winbio-runtime/winbio.dll",
            "target/winbio-runtime/i686/winbio.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn resutils_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["resutils-dll"])),
            Action::ResutilsDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                "resutils-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::ResutilsDll(resutils_dll::BuildOptions {
                target: resutils_dll::Target::I686,
                build_std: true,
            })
        );
        for options in [
            vec!["resutils-dll", "--build-std"],
            vec!["resutils-dll", "--target", "bad"],
            vec!["resutils-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "resutils-dll",
            "target/resutils-runtime/resutils.dll",
            "target/resutils-runtime/i686/resutils.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn regapi_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["regapi-dll"])),
            Action::RegapiDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                "regapi-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::RegapiDll(regapi_dll::BuildOptions {
                target: regapi_dll::Target::I686,
                build_std: true,
            })
        );
        for options in [
            vec!["regapi-dll", "--build-std"],
            vec!["regapi-dll", "--target", "bad"],
            vec!["regapi-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "regapi-dll",
            "target/regapi-runtime/regapi.dll",
            "target/regapi-runtime/i686/regapi.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn samlib_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["samlib-dll"])),
            Action::SamlibDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                "samlib-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::SamlibDll(samlib_dll::BuildOptions {
                target: samlib_dll::Target::I686,
                build_std: true,
            })
        );
        for options in [
            vec!["samlib-dll", "--build-std"],
            vec!["samlib-dll", "--target", "bad"],
            vec!["samlib-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "samlib-dll",
            "target/samlib-runtime/samlib.dll",
            "target/samlib-runtime/i686/samlib.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn npptools_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["npptools-dll"])),
            Action::NpptoolsDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                "npptools-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::NpptoolsDll(npptools_dll::BuildOptions {
                target: npptools_dll::Target::I686,
                build_std: true,
            })
        );
        for options in [
            vec!["npptools-dll", "--build-std"],
            vec!["npptools-dll", "--target", "bad"],
            vec!["npptools-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "npptools-dll",
            "target/npptools-runtime/npptools.dll",
            "target/npptools-runtime/i686/npptools.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn feclient_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["feclient-dll"])),
            Action::FeclientDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                "feclient-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::FeclientDll(feclient_dll::BuildOptions {
                target: feclient_dll::Target::I686,
                build_std: true,
            })
        );
        for options in [
            vec!["feclient-dll", "--build-std"],
            vec!["feclient-dll", "--target", "bad"],
            vec!["feclient-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "feclient-dll",
            "target/feclient-runtime/feclient.dll",
            "target/feclient-runtime/i686/feclient.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn utildll_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["utildll-dll"])),
            Action::UtildllDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                "utildll-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::UtildllDll(utildll_dll::BuildOptions {
                target: utildll_dll::Target::I686,
                build_std: true,
            })
        );
        for options in [
            vec!["utildll-dll", "--build-std"],
            vec!["utildll-dll", "--target", "bad"],
            vec!["utildll-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "utildll-dll",
            "target/utildll-runtime/utildll.dll",
            "target/utildll-runtime/i686/utildll.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn wmasf_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["wmasf-dll"])),
            Action::WmasfDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                "wmasf-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::WmasfDll(wmasf_dll::BuildOptions {
                target: wmasf_dll::Target::I686,
                build_std: true,
            })
        );
        for options in [
            vec!["wmasf-dll", "--build-std"],
            vec!["wmasf-dll", "--target", "bad"],
            vec!["wmasf-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "wmasf-dll",
            "target/wmasf-runtime/wmasf.dll",
            "target/wmasf-runtime/i686/wmasf.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn dhcpcsvc6_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["dhcpcsvc6-dll"])),
            Action::Dhcpcsvc6Dll(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                "dhcpcsvc6-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::Dhcpcsvc6Dll(dhcpcsvc6_dll::BuildOptions {
                target: dhcpcsvc6_dll::Target::I686,
                build_std: true,
            })
        );
        for options in [
            vec!["dhcpcsvc6-dll", "--build-std"],
            vec!["dhcpcsvc6-dll", "--target", "bad"],
            vec!["dhcpcsvc6-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "dhcpcsvc6-dll",
            "target/dhcpcsvc6-runtime/dhcpcsvc6.dll",
            "target/dhcpcsvc6-runtime/i686/dhcpcsvc6.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn svrapi_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["svrapi-dll"])),
            Action::SvrapiDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                "svrapi-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::SvrapiDll(svrapi_dll::BuildOptions {
                target: svrapi_dll::Target::I686,
                build_std: true,
            })
        );
        for options in [
            vec!["svrapi-dll", "--build-std"],
            vec!["svrapi-dll", "--target", "bad"],
            vec!["svrapi-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "svrapi-dll",
            "target/svrapi-runtime/svrapi.dll",
            "target/svrapi-runtime/i686/svrapi.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn msdelta_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["msdelta-dll"])),
            Action::MsdeltaDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                "msdelta-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::MsdeltaDll(msdelta_dll::BuildOptions {
                target: msdelta_dll::Target::I686,
                build_std: true,
            })
        );
        for options in [
            vec!["msdelta-dll", "--build-std"],
            vec!["msdelta-dll", "--target", "bad"],
            vec!["msdelta-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "msdelta-dll",
            "target/msdelta-runtime/msdelta.dll",
            "target/msdelta-runtime/i686/msdelta.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn xpssvcs_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["xpssvcs-dll"])),
            Action::XpssvcsDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                "xpssvcs-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::XpssvcsDll(xpssvcs_dll::BuildOptions {
                target: xpssvcs_dll::Target::I686,
                build_std: true,
            })
        );
        for options in [
            vec!["xpssvcs-dll", "--build-std"],
            vec!["xpssvcs-dll", "--target", "bad"],
            vec!["xpssvcs-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "xpssvcs-dll",
            "target/xpssvcs-runtime/xpssvcs.dll",
            "target/xpssvcs-runtime/i686/xpssvcs.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn wlanui_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["wlanui-dll"])),
            Action::WlanuiDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                "wlanui-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::WlanuiDll(wlanui_dll::BuildOptions {
                target: wlanui_dll::Target::I686,
                build_std: true,
            })
        );
        for options in [
            vec!["wlanui-dll", "--build-std"],
            vec!["wlanui-dll", "--target", "bad"],
            vec!["wlanui-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "wlanui-dll",
            "target/wlanui-runtime/wlanui.dll",
            "target/wlanui-runtime/i686/wlanui.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn ksuser_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["ksuser-dll"])),
            Action::KsuserDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                "ksuser-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::KsuserDll(ksuser_dll::BuildOptions {
                target: ksuser_dll::Target::I686,
                build_std: true,
            })
        );
        for options in [
            vec!["ksuser-dll", "--build-std"],
            vec!["ksuser-dll", "--target", "bad"],
            vec!["ksuser-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "ksuser-dll",
            "target/ksuser-runtime/ksuser.dll",
            "target/ksuser-runtime/i686/ksuser.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn d3d12core_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["d3d12core-dll"])),
            Action::D3d12coreDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                "d3d12core-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::D3d12coreDll(d3d12core_dll::BuildOptions {
                target: d3d12core_dll::Target::I686,
                build_std: true,
            })
        );
        for options in [
            vec!["d3d12core-dll", "--build-std"],
            vec!["d3d12core-dll", "--target", "bad"],
            vec!["d3d12core-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "d3d12core-dll",
            "target/d3d12core-runtime/d3d12core.dll",
            "target/d3d12core-runtime/i686/d3d12core.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn mf3216_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["mf3216-dll"])),
            Action::Mf3216Dll(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                "mf3216-dll",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::Mf3216Dll(mf3216_dll::BuildOptions {
                target: mf3216_dll::Target::I686,
                build_std: true,
            })
        );
        for options in [
            vec!["mf3216-dll", "--build-std"],
            vec!["mf3216-dll", "--target", "bad"],
            vec!["mf3216-dll", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "mf3216-dll",
            "target/mf3216-runtime/mf3216.dll",
            "target/mf3216-runtime/i686/mf3216.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn stdole32_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["stdole32-tlb"])),
            Action::Stdole32Tlb(Default::default())
        );
        for (triple, target) in [
            ("x86_64-pc-windows-gnu", version_dll::Target::X86_64),
            ("i686-pc-windows-gnu", version_dll::Target::I686),
        ] {
            assert_eq!(
                parse(&args(&["stdole32-tlb", "--target", triple])),
                Action::Stdole32Tlb(stdole32_tlb::BuildOptions {
                    target,
                    build_std: false,
                })
            );
        }
        for options in [
            vec!["stdole32-tlb", "--build-std"],
            vec!["stdole32-tlb", "--target", "bad"],
            vec!["stdole32-tlb", "--unknown"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "stdole32-tlb",
            "target/stdole32-runtime/stdole32.tlb",
            "target/stdole32-runtime/i686/stdole32.tlb",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn wmilib_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            parse(&args(&["wmilib-sys"])),
            Action::WmilibSys(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                "wmilib-sys",
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::WmilibSys(wmilib_sys::BuildOptions {
                target: wmilib_sys::Target::I686,
                build_std: true,
            })
        );
        for options in [
            vec!["wmilib-sys", "--build-std"],
            vec!["wmilib-sys", "--target", "bad"],
        ] {
            assert_eq!(parse(&args(&options)), Action::Usage);
        }
        for text in [
            "wmilib-sys",
            "target/wmilib-runtime/wmilib.sys",
            "target/wmilib-runtime/i686/wmilib.sys",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn apisetschema_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        let command = "apisetschema-dll";
        assert_eq!(
            parse(&args(&[command])),
            Action::ApisetschemaDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[command, "--target", "i686-pc-windows-gnu"])),
            Action::ApisetschemaDll(apisetschema_dll::BuildOptions {
                target: apisetschema_dll::Target::I686,
                build_std: false
            })
        );
        assert_eq!(parse(&args(&[command, "--build-std"])), Action::Usage);
        assert_eq!(parse(&args(&[command, "--target", "bad"])), Action::Usage);
        for text in [
            command,
            "target/apisetschema-runtime/apisetschema.dll",
            "target/apisetschema-runtime/i686/apisetschema.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn bcryptprimitives_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        let command = "bcryptprimitives-dll";
        assert_eq!(
            parse(&args(&[command])),
            Action::BcryptprimitivesDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                command,
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::BcryptprimitivesDll(bcryptprimitives_dll::BuildOptions {
                target: bcryptprimitives_dll::Target::I686,
                build_std: true
            })
        );
        assert_eq!(parse(&args(&[command, "--build-std"])), Action::Usage);
        assert_eq!(parse(&args(&[command, "--target", "bad"])), Action::Usage);
        for text in [
            command,
            "target/bcryptprimitives-runtime/bcryptprimitives.dll",
            "target/bcryptprimitives-runtime/i686/bcryptprimitives.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn msvcp140_codecvt_ids_command_parses_targets_and_is_in_help() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        let command = "msvcp140_codecvt_ids-dll";
        assert_eq!(
            parse(&args(&[command])),
            Action::Msvcp140CodecvtIdsDll(Default::default())
        );
        assert_eq!(
            parse(&args(&[
                command,
                "--target",
                "i686-pc-windows-gnu",
                "--build-std"
            ])),
            Action::Msvcp140CodecvtIdsDll(msvcp140_codecvt_ids_dll::BuildOptions {
                target: msvcp140_codecvt_ids_dll::Target::I686,
                build_std: true
            })
        );
        assert_eq!(parse(&args(&[command, "--build-std"])), Action::Usage);
        assert_eq!(parse(&args(&[command, "--target", "bad"])), Action::Usage);
        for text in [
            command,
            "target/msvcp140_codecvt_ids-runtime/msvcp140_codecvt_ids.dll",
            "target/msvcp140_codecvt_ids-runtime/i686/msvcp140_codecvt_ids.dll",
        ] {
            assert!(USAGE.contains(text));
        }
    }

    #[test]
    fn parses_every_command_shape() {
        let args = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(parse(&args(&[])), Action::Help);
        assert_eq!(parse(&args(&["-h"])), Action::Help);
        assert_eq!(parse(&args(&["--help"])), Action::Help);
        assert_eq!(parse(&args(&["coverage"])), Action::Coverage);
        assert_eq!(parse(&args(&["version-dll"])), Action::VersionDll);
        assert_eq!(
            parse(&args(&["compare", "dlls/x", "mpf-x"])),
            Action::Compare {
                wine_dir: "dlls/x".into(),
                krate: "mpf-x".into()
            }
        );
        assert_eq!(parse(&args(&["dlls"])), Action::Dlls);
        assert_eq!(
            parse(&args(&["compare-all"])),
            Action::CompareAll { watch: None }
        );
        assert_eq!(
            parse(&args(&["compare-all", "--watch", "30"])),
            Action::CompareAll { watch: Some(30) }
        );
        assert_eq!(
            parse(&args(&["compare-all", "--watch", "0"])),
            Action::CompareAll { watch: Some(0) }
        );
        assert_eq!(parse(&args(&["unknown"])), Action::Usage);
        assert_eq!(parse(&args(&["compare"])), Action::Usage);
        assert_eq!(parse(&args(&["coverage", "extra"])), Action::Usage);
        assert_eq!(parse(&args(&["version-dll", "extra"])), Action::Usage);
        assert_eq!(parse(&args(&["version-dll", "--help"])), Action::Usage);
        assert_eq!(parse(&args(&["dlls", "extra"])), Action::Usage);
        assert_eq!(parse(&args(&["compare-all", "--watch"])), Action::Usage);
        assert_eq!(
            parse(&args(&["compare-all", "--watch", "soon"])),
            Action::Usage
        );
        assert_eq!(
            parse(&args(&["compare-all", "--watch", "-1"])),
            Action::Usage
        );
        assert_eq!(parse(&args(&["compare-all", "--loop", "5"])), Action::Usage);
    }

    #[test]
    fn parses_version_dll_targets_and_rejects_invalid_combinations() {
        let parse_version = |options: &[&str]| {
            let args: Vec<String> = std::iter::once("version-dll")
                .chain(options.iter().copied())
                .map(str::to_owned)
                .collect();
            parse(&args)
        };
        for options in [
            vec!["--target", "i686-pc-windows-gnu", "--build-std"],
            vec!["--build-std", "--target", "i686-pc-windows-gnu"],
        ] {
            assert_eq!(
                parse_version(&options),
                Action::VersionDllWithOptions(version_dll::BuildOptions {
                    target: version_dll::Target::I686,
                    build_std: true,
                })
            );
        }
        assert_eq!(
            parse_version(&["--target", "i686-pc-windows-gnu"]),
            Action::VersionDllWithOptions(version_dll::BuildOptions {
                target: version_dll::Target::I686,
                build_std: false,
            })
        );
        assert_eq!(
            parse_version(&["--target", "x86_64-pc-windows-gnu"]),
            Action::VersionDllWithOptions(version_dll::BuildOptions::default())
        );
        for options in [
            vec!["--build-std"],
            vec!["--target", "x86_64-pc-windows-gnu", "--build-std"],
            vec!["--target", "aarch64-pc-windows-msvc"],
            vec!["--target"],
            vec![
                "--target",
                "i686-pc-windows-gnu",
                "--build-std",
                "--build-std",
            ],
        ] {
            assert_eq!(parse_version(&options), Action::Usage, "{options:?}");
        }
    }

    #[test]
    fn parses_acledit_dll_targets_and_rejects_invalid_combinations() {
        let parse_acledit = |options: &[&str]| {
            let args: Vec<String> = std::iter::once("acledit-dll")
                .chain(options.iter().copied())
                .map(str::to_owned)
                .collect();
            parse(&args)
        };
        assert_eq!(
            parse_acledit(&[]),
            Action::AcleditDll(acledit_dll::BuildOptions::default())
        );
        assert_eq!(
            parse_acledit(&["--target", "x86_64-pc-windows-gnu"]),
            Action::AcleditDll(acledit_dll::BuildOptions::default())
        );
        for build_std in [false, true] {
            let mut options = vec!["--target", "i686-pc-windows-gnu"];
            if build_std {
                options.push("--build-std");
            }
            assert_eq!(
                parse_acledit(&options),
                Action::AcleditDll(acledit_dll::BuildOptions {
                    target: acledit_dll::Target::I686,
                    build_std,
                })
            );
        }
        assert_eq!(
            parse_acledit(&["--build-std", "--target", "i686-pc-windows-gnu"]),
            Action::AcleditDll(acledit_dll::BuildOptions {
                target: acledit_dll::Target::I686,
                build_std: true,
            })
        );
        for options in [
            vec!["--build-std"],
            vec!["--target", "x86_64-pc-windows-gnu", "--build-std"],
            vec!["--target", "aarch64-pc-windows-msvc"],
            vec!["--target"],
            vec![
                "--target",
                "i686-pc-windows-gnu",
                "--target",
                "i686-pc-windows-gnu",
            ],
            vec![
                "--target",
                "i686-pc-windows-gnu",
                "--build-std",
                "--build-std",
            ],
            vec!["--help"],
            vec!["extra"],
        ] {
            assert_eq!(parse_acledit(&options), Action::Usage, "{options:?}");
        }
    }

    #[test]
    fn acledit_dll_command_reports_failure_and_is_listed_in_help() {
        assert_eq!(
            execute(
                Action::AcleditDll(acledit_dll::BuildOptions::default()),
                "false"
            ),
            ExitCode::FAILURE
        );
        assert!(USAGE.contains("acledit-dll"));
        assert!(USAGE.contains("target/acledit-runtime/acledit.dll"));
        assert!(USAGE.contains("target/acledit-runtime/i686/acledit.dll"));
    }

    #[test]
    fn fontsub_dll_command_parses_targets_and_is_listed_in_help() {
        let command = |options: &[&str]| {
            parse(
                &std::iter::once("fontsub-dll")
                    .chain(options.iter().copied())
                    .map(str::to_owned)
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(
            command(&[]),
            Action::FontsubDll(fontsub_dll::BuildOptions::default())
        );
        assert_eq!(
            command(&["--target", "x86_64-pc-windows-gnu"]),
            Action::FontsubDll(fontsub_dll::BuildOptions::default())
        );
        for build_std in [false, true] {
            let mut options = vec!["--target", "i686-pc-windows-gnu"];
            if build_std {
                options.push("--build-std");
            }
            assert_eq!(
                command(&options),
                Action::FontsubDll(fontsub_dll::BuildOptions {
                    target: fontsub_dll::Target::I686,
                    build_std,
                })
            );
        }
        for options in [
            vec!["--build-std"],
            vec!["--target"],
            vec!["--target", "unsupported"],
            vec!["--help"],
            vec!["extra"],
        ] {
            assert_eq!(command(&options), Action::Usage);
        }
        assert_eq!(execute(command(&[]), "false"), ExitCode::FAILURE);
        assert!(USAGE.contains("fontsub-dll"));
        assert!(USAGE.contains("target/fontsub-runtime/fontsub.dll"));
        assert!(USAGE.contains("target/fontsub-runtime/i686/fontsub.dll"));
    }

    #[test]
    fn executes_help_and_usage() {
        assert_eq!(execute(Action::Help, "cargo"), ExitCode::SUCCESS);
        assert_eq!(execute(Action::Usage, "cargo"), ExitCode::from(2));
    }

    #[test]
    fn executes_coverage_through_the_given_cargo() {
        // `false` fails at the first step, so no real coverage run starts.
        assert_eq!(execute(Action::Coverage, "false"), ExitCode::FAILURE);
    }

    #[test]
    fn version_dll_command_reports_cargo_failure() {
        assert_eq!(execute(Action::VersionDll, "false"), ExitCode::FAILURE);
    }

    #[test]
    fn version_dll_command_is_listed_in_help() {
        assert!(USAGE.contains("version-dll"));
        assert!(USAGE.contains("target/version-runtime/version.dll"));
        assert!(USAGE.contains("target/version-runtime/i686/version.dll"));
        assert!(USAGE.contains("--build-std: i686 only"));
    }

    #[test]
    fn executes_the_phase5_commands_with_the_refs_override() {
        let tmp = TempDir::new();
        let empty = tmp.0.join("empty-refs");
        std::fs::create_dir_all(&empty).unwrap();
        // No reference tree under the override: both commands fail cleanly.
        assert_eq!(
            execute_with_refs(Action::Dlls, "cargo", Some(empty.clone().into_os_string())),
            ExitCode::FAILURE
        );
        assert_eq!(
            execute_with_refs(
                Action::CompareAll { watch: None },
                "cargo",
                Some(empty.into_os_string())
            ),
            ExitCode::FAILURE
        );
    }

    #[test]
    fn coverage_command_is_listed_in_help() {
        assert!(USAGE.contains("coverage"));
        assert!(USAGE.contains("every file"));
    }

    #[test]
    fn the_phase5_commands_are_listed_in_help() {
        assert!(USAGE.contains("compare-all"));
        assert!(USAGE.contains("--watch"));
        assert!(USAGE.contains("report.txt"));
        assert!(USAGE.contains("dlls"));
    }

    #[test]
    fn compare_accepts_equal_and_different_trees() {
        let tmp = TempDir::new();
        let root = tmp.0.join("project");
        let refs = tmp.0.join("refs");
        let port = root.join("crates/mpf-demo/src");
        let reference = refs.join("wine/dlls/demo");
        std::fs::create_dir_all(&port).unwrap();
        std::fs::create_dir_all(&reference).unwrap();
        std::fs::write(port.join("lib.rs"), "same").unwrap();
        std::fs::write(reference.join("lib.rs"), "same").unwrap();
        assert_eq!(
            compare_at(&root, &refs, "dlls/demo", "mpf-demo", "diff"),
            ExitCode::SUCCESS
        );

        std::fs::write(reference.join("lib.rs"), "different").unwrap();
        assert_eq!(
            compare_at(&root, &refs, "dlls/demo", "mpf-demo", "diff"),
            ExitCode::SUCCESS
        );
    }

    #[test]
    fn compare_reports_missing_diff_command() {
        let tmp = TempDir::new();
        assert_eq!(
            compare_at(
                &tmp.0,
                &tmp.0,
                "anything",
                "anything",
                "mpf-no-such-diff-command"
            ),
            ExitCode::FAILURE
        );
    }

    #[test]
    fn project_root_is_workspace_parent() {
        assert!(project_root().join("Cargo.toml").is_file());
    }

    #[test]
    fn refs_root_defaults_to_sibling_repos_or_env_override() {
        let root = Path::new("/project");
        assert_eq!(refs_root(root, None), PathBuf::from("/project/../repos"));
        assert_eq!(
            refs_root(root, Some("/elsewhere".into())),
            PathBuf::from("/elsewhere")
        );
    }

    #[test]
    fn compare_command_fails_for_missing_port_crate() {
        // diff of a nonexistent path exits 2, which compare treats as failure.
        assert_eq!(
            execute(
                Action::Compare {
                    wine_dir: "dlls/none".into(),
                    krate: "mpf-no-such-crate".into()
                },
                "cargo"
            ),
            ExitCode::FAILURE
        );
    }
}
