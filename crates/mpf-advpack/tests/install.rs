use mpf_advpack::*;

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn env(found: bool) -> InstallEnvironment {
    InstallEnvironment {
        current_dir: w(r"C:\cwd"),
        windows_dir: w(r"C:\Windows"),
        inf_in_current_dir: found,
    }
}

#[test]
fn install_paths_preserve_wines_separator_and_search_rules() {
    for (inf, dir, found, expected) in [
        (r"C:\pkg\setup.inf", Some(r"D:\ignored"), false, r"C:\pkg"),
        (r"sub\setup.inf", None, true, "sub"),
        ("setup.inf", Some(r"D:\src"), true, r"D:\src"),
        ("setup.inf", Some(""), true, r"C:\cwd"),
        ("setup.inf", None, false, r"C:\Windows\INF"),
        (r"\setup.inf", None, true, ""),
    ] {
        let dir = dir.map(w);
        let plan = plan_inf_install(Some(&w(inf)), None, dir.as_deref(), 0, &env(found)).unwrap();
        assert_eq!(plan.working_dir, w(expected));
        assert_eq!(plan.section, w("DefaultInstall"));
        let filename = if inf.contains('\\') {
            r"\setup.inf"
        } else {
            "setup.inf"
        };
        assert_eq!(plan.inf_filename, w(filename));
        assert_eq!(plan.open_path, w(&format!("{expected}\\{filename}")));
    }
    let plan = plan_inf_install(
        Some(&w("setup.inf\0ignored")),
        Some(&w("Custom")),
        None,
        1,
        &env(false),
    )
    .unwrap();
    assert_eq!(plan.open_path, w("setup.inf"));
    assert_eq!(plan.section, w("Custom"));
    assert_eq!(
        plan_inf_install(None, None, None, 0, &env(false)),
        Err(InstallError::MissingInf)
    );
}

#[test]
fn setup_dispatch_validates_null_but_not_empty_and_ignores_update_helpers_flag() {
    assert_eq!(
        plan_run_setup(None, None, Some(&[]), 0, &env(false)),
        Err(InstallError::InvalidArgument)
    );
    assert_eq!(
        plan_run_setup(Some(&[]), None, None, 1, &env(false)),
        Err(InstallError::InvalidArgument)
    );
    assert_eq!(
        plan_run_setup(Some(&w("app.exe")), None, Some(&[]), 0x10, &env(false)).unwrap(),
        SetupPlan::Process {
            command: w("app.exe"),
            directory: vec![]
        }
    );
    let SetupPlan::Inf(plan) =
        plan_run_setup(Some(&w("setup.inf")), None, Some(&w("src")), 5, &env(false)).unwrap()
    else {
        panic!("expected INF")
    };
    assert_eq!(plan.flags, 5);
    assert_eq!(plan.open_path, w("setup.inf"));
}

#[test]
fn launch_inf_maps_only_lis_bits_and_handles_null_separately() {
    for (text, flags) in [
        ("", 0),
        ("1", 4),
        ("2", 8),
        ("3", 12),
        ("4", 0),
        (" -1tail", 12),
        ("0x3", 0),
    ] {
        let plan = plan_launch_inf_section(
            Some(&w(&format!("\"a,b.inf\",,{text},ignored"))),
            &env(true),
        )
        .unwrap();
        assert_eq!(plan.flags, flags);
        assert_eq!(plan.inf_filename, w("a,b.inf"));
        assert_eq!(plan.section, w("DefaultInstall"));
    }
    assert_eq!(
        plan_launch_inf_section(None, &env(true)),
        Err(InstallError::NullCommandLine)
    );
    assert_eq!(
        plan_launch_inf_section(Some(&[]), &env(true)),
        Err(InstallError::MissingInf)
    );
}

#[test]
fn launch_ex_does_not_invent_missing_flags_or_a_missing_inf() {
    assert_eq!(
        plan_launch_inf_section_ex(None, &env(true)),
        Err(InstallError::NullCommandLine)
    );
    assert_eq!(
        plan_launch_inf_section_ex(Some(&w("a.inf,,a.cab,0")), &env(true)),
        Err(InstallError::RelativePaths)
    );
    assert_eq!(
        plan_launch_inf_section_ex(Some(&w(r"C:\a.inf,,,")), &env(true)),
        Err(InstallError::UninitializedFlags)
    );
    assert_eq!(
        plan_launch_inf_section_ex(Some(&w(r",,C:\a.cab,0")), &env(true)),
        Err(InstallError::MissingInf)
    );
    let plan = plan_launch_inf_section_ex(Some(&w(r"a.inf,,C:\pkg\a.cab,0")), &env(false)).unwrap();
    assert_eq!(plan.install.working_dir, w("C:\\pkg\\"));
    assert_eq!(
        plan.extraction,
        Some(CabExtraction {
            cabinet: w(r"C:\pkg\a.cab"),
            directory: w("C:\\pkg\\"),
            file_list: w("a.inf")
        })
    );
}

#[test]
fn cabinet_requires_all_three_names_and_ignores_extraction_failure() {
    for (cab, inf, source, extract) in [
        ("a.cab", "a.inf", "src", true),
        ("", "a.inf", "src", false),
        ("a.cab", "", "src", false),
        ("a.cab", "a.inf", "", false),
    ] {
        let plan = plan_execute_cab(
            Some(&w(cab)),
            Some(&w(inf)),
            None,
            &w(source),
            0,
            &env(true),
        )
        .unwrap();
        assert_eq!(plan.extraction.is_some(), extract);
    }
    let plan = plan_execute_cab(
        Some(&w("a.cab")),
        Some(&w("a.inf")),
        None,
        &w("src"),
        0,
        &env(true),
    )
    .unwrap();
    let mut stages = vec![];
    assert_eq!(
        execute_cab_with(
            &plan,
            |_| E_FAIL,
            |stage, _| {
                stages.push(stage);
                S_OK
            }
        ),
        S_OK
    );
    assert_eq!(
        stages,
        vec![
            InstallStage::Initialize,
            InstallStage::SetupApi,
            InstallStage::Advanced
        ]
    );
    for (stop, status) in [
        (InstallStage::Initialize, E_FAIL),
        (InstallStage::SetupApi, 1),
        (InstallStage::Advanced, E_INVALIDARG),
    ] {
        stages.clear();
        assert_eq!(
            execute_cab_with(
                &plan,
                |_| S_OK,
                |stage, _| {
                    stages.push(stage);
                    if stage == stop {
                        status
                    } else {
                        S_OK
                    }
                }
            ),
            status
        );
        assert_eq!(stages.last(), Some(&stop));
    }
}

#[test]
fn admin_check_is_lazy_and_advanced_stages_stop_on_any_nonzero_status() {
    for (found, field) in [
        (false, Some(1)),
        (true, None),
        (true, Some(0)),
        (true, Some(2)),
    ] {
        assert_eq!(
            check_admin_rights(found, field, || panic!("unexpected admin query")),
            Ok(())
        );
    }
    assert_eq!(
        check_admin_rights(true, Some(1), || false),
        Err(AdvpackError::Failed)
    );
    assert_eq!(check_admin_rights(true, Some(1), || true), Ok(()));
    let mut seen = vec![];
    assert_eq!(
        run_advanced_install(|stage| {
            seen.push(stage);
            S_OK
        }),
        S_OK
    );
    assert_eq!(
        seen,
        vec![
            AdvancedStage::CheckAdminRights,
            AdvancedStage::RunPreSetupCommands,
            AdvancedStage::RegisterOcxs,
            AdvancedStage::PerUserInstall,
            AdvancedStage::RunPostSetupCommands,
            AdvancedStage::DelDirs
        ]
    );
    for stop in seen {
        let mut called = vec![];
        assert_eq!(
            run_advanced_install(|stage| {
                called.push(stage);
                if stage == stop {
                    1
                } else {
                    S_OK
                }
            }),
            1
        );
        assert_eq!(called.last(), Some(&stop));
    }
}
