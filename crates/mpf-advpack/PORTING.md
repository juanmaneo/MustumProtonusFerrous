# Wine advpack port status

Reference: Wine 11.22, `dlls/advpack` (`advpack.c`, `files.c`, `install.c`, `reg.c`, with
`advpack.spec` exports). This crate is a **partial, headless model** of the DLL. It is not a
replacement for `advpack.dll`: setupapi, cabinet, registry, process launch and file-system
effects are not performed. Status: **partial**.

## Inventory and coverage

Coverage: `cargo llvm-cov -p mpf-advpack --no-cfg-coverage` reports 100% of regions (935/935),
functions (117/117) and lines (815/815), with every file at 100%.

| Wine source | Real behavior | Rust coverage after this change |
| --- | --- | --- |
| `advpack.c` `strip_quotes` | Drops one pair of single quotes from a token | `strip_quotes` over a NUL-terminated buffer and size |
| `install.c` `get_parameter`, `is_full_path` | Parameter tokenizer; full-path recognition | `get_parameter`, `is_full_path` |
| `files.c` `DelNodeW`, `DelNodeRunDLL32W` | Null/empty pathname check; `ADN_DEL_IF_EMPTY`; RunDLL32 command-line parsing | `del_node_with`, `del_node_rundll32_with`, `parse_del_node_rundll32`, `delete_node_tree` over `DeleteTreeFs` (no real deletion) |
| `advpack.c` `TranslateInfStringW/ExW`, `CloseINFEngine` | Pointer/required-size argument checks; `CloseINFEngine` NULL-handle check | `check_translate_inf_string`, `check_translate_inf_string_ex`, `check_close_inf_engine`; the INF line lookup and `SetupCloseInfFile` are not ported |
| `advpack.c` `set_ldids`, `get_dest_dir` | Install-section LDIDs and destination-field lookup through the INF | `set_ldids` over an abstract `InfSource`, `DestinationFields` |
| `advpack.c` `SetPerUserSecValuesW`, `UserInstStubWrapperW` | Active Setup write plan, rollback flag, stub command selection | `set_per_user_values` over `PerUserStore`, `user_stub_command` |
| `files.c` `AddDelBackupEntryW`, `FileSaveMarkNotExistW` | Per-entry add/remove decisions from the flags; `FileSaveMarkNotExistW` passes `AADBE_DEL_ENTRY` | `backup_entry_operations` (reports `Delete` when bit 0 is clear); INI path not ported |
| `files.c` `ExtractFilesW`, `AdvInstallFileW` | Argument checks; cabinet file-list selection and count check | `check_extract_files_args`, `select_cabinet_files`, `check_adv_install_file_args`; no cabinet decompression or copying |
| `install.c` `RunSetupCommandW`, `LaunchINFSectionW`, `LaunchINFSectionExW` | Command/parameter parsing, INF/section/working-directory selection, ExecuteCab sequencing | `plan_run_setup`, `plan_launch_inf_section`, `parse_launch_inf_section_ex` / `plan_launch_inf_section_ex`, `plan_inf_install`, `plan_execute_cab`, `execute_cab_with`; no process launch or INF installation |
| `install.c` `check_admin_rights`, `adv_install` | Admin query only when a `CheckAdminRights` line has field 1; stage order; stop at the first non-`S_OK` stage | `check_admin_rights`, `run_advanced_install`; the caller supplies the admin result (`IsNTAdmin` in `advpack.c` is not ported) |
| `reg.c` `RegInstallW` | `Strings` write order, `%SystemRoot%` substitution, quoting | `reg_install_strings`; no registry writes |
| `advpack.c` `RegisterOCX`, `do_ocx_reg` | `@`-prefixed skip, flag/param parsing, OCX dispatch | `parse_register_ocx`, `should_register_ocx`, `invoke_ocx_registration` (the callback stands in for `do_ocx_reg`) |
| `advpack.spec` exports | Names only | Not used as a behavior source |

Not ported, Wine stubs (each logs FIXME `stub` and returns a fixed value): `NeedRebootInit`,
`NeedReboot`, `RebootCheckOnInstall`, `RegRestoreAll`, `RegSaveRestore(OnINF)`,
`FileSaveRestore(OnINF)`, `UserUnInstStubWrapper`.

Not ported, OS-bound or not modeled: `OpenINFEngine`, `IsNTAdmin`, `DoInfInstall` execution,
`GetVersionFromFile(Ex)`, and the ANSI (`*A`) wrappers beyond argument conversion.

## Portable-model boundaries

- Setupapi INF parsing and installation, and the line lookup in `TranslateInfString(ExW)`,
  are OS-bound. Only the argument checks are ported. `SetupCloseInfFile` is OS-bound.
- Registry access (`reg.c` writes, Active Setup keys) goes through caller-supplied traits or
  returns plans. No registry is touched.
- Cabinet decompression, file copying, and actual file deletion are not performed.
  `DeleteTreeFs` abstracts the file system.
- Process launch (`launch_exe`, `RunSetupCommand`, `LaunchINFSection*` execution) is not
  performed. Plans describe the command that Wine would run.
- `do_ocx_reg` execution is replaced by the caller-supplied callback in
  `invoke_ocx_registration`.
- `adv_install` wraps `RegisterOCXs` in `OleInitialize`/`OleUninitialize`. That COM setup is
  not modeled.
- `AddDelBackupEntry`: `backup_entry_operations` ignores `backup_dir` and `base_name`. Those
  determine the OS-bound INI path, and the INI write itself is not performed.
- Wine's 512-unit `SetupGetLineTextW` buffer and MAX_PATH truncation of DelNode child paths are
  not modeled.
- `SetupGetStringFieldW` fields are not truncated: Wine fails and leaves the buffer unwritten.
- `todo_wine` expectations in Wine's tests mark results Wine does not yet produce. They are not
  required behavior here.

## Tests and sources

Public-API integration tests live in `tests/*.rs`. `tests/wine_conformance.rs` seeds cases
from Wine's `dlls/advpack/tests` and cites each Wine test in a comment:

- `advpack.c`: `delnode_test`, `translateinfstring_test`, `translateinfstringex_test`,
  `setperusersecvalues_test`.
- `files.c`: `test_AddDelBackupEntry`, `test_ExtractFiles`, `test_AdvInstallFile`.
- `install.c`: `test_RunSetupCommand`, `test_LaunchINFSectionEx`, `test_RegisterOCXs`.

Not seeded: `test_LaunchINFSection` (the non-Ex variant is covered only by the shared planning
code), `version_test` (version resources are not ported), and `get_progfiles_dir` (a
test-environment helper). `selfreg.c` is a test-only DLL for self-registration and is not used
by the port.

Test provenance:

- `check_close_inf_engine` was added with a failing test first (the initial run failed to
  compile on the missing function), then implemented.
- Other coverage-driving tests were written against behavior that already existed. They are
  not a claim of a new Wine differential run. Expected rows in `src/oracle_checks.rs` and
  `src/edge_checks.rs` were derived by hand from Wine's C helpers; no compiled Wine output was
  used.
- Tests that drive generic closure parameters (`execute_cab_with`, `check_admin_rights`,
  `run_advanced_install`, `invoke_ocx_registration`) go through one helper per function so each
  generic function has a single instance under coverage measurement.
