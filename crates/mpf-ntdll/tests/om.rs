//! Integration tests for `mpf_ntdll::om`.
//!
//! The `test_*` cases named after Wine's `dlls/ntdll/tests/om.c` cases are
//! ported to the in-memory namespace. The `test_model_*` cases cover the
//! behaviour that the Wine rules imply but no Wine test names.
//!
//! `test_symboliclink` covers the named-link subset: create a link with a
//! non-empty UTF-16 target, open the link itself, check `OBJ_OPENIF`, collision,
//! and type-mismatch statuses, then create and open an object through one
//! absolute target. The model deterministically reports
//! `STATUS_OBJECT_NAME_EXISTS` for `OBJ_OPENIF` (Wine accepts that or success
//! across Windows versions). Link privilege/security checks, pointer and handle
//! faults, OS-version-dependent nameless-create behavior, OS-backed `\DosDevices`,
//! `\??\`, and `NUL` resolution, wineserver handle lifetime, and concurrent
//! namespace operations remain unmodelled.
//!
//! `test_query_directory` covers an empty directory and two direct `MUTANT`
//! entries, preserving stored name casing and kind, Wine's flexible first-entry
//! ordering, restart/single/all-entry cursor behavior, and the deterministic x64
//! buffer rows. The model uses newest-first order and keeps it stable across
//! queries. Null-handle/context-pointer faults, a null return-length pointer,
//! WoW64-dependent sizes/statuses, live handles, and native type-name strings
//! are not represented by this safe API.
//!
//! Other cases are not ported, because they need live kernel objects, handles,
//! or the OS: `test_namespace_pipe` and the `\??\PIPE\om.c-mutant` row of
//! `test_name_collisions` (`\??\` is not modelled), `test_all_kernel_objects`,
//! `test_query_object`, `test_null_device`, `test_process`, `test_token`,
//! `test_duplicate_object`, `test_object_types`, `test_get_next_*`,
//! `test_globalroot`, `test_object_identity`, `test_object_permanence`,
//! `test_zero_access`, `test_NtAllocateReserveObject`, the handle-level
//! `test_type_mismatch`, the pointer-misalignment rows (`0xdeadbeef`,
//! `DATATYPE_MISALIGNMENT`), and the checks that a name disappears after its
//! handle closes.

use mpf_ntdll::ntstatus::{
    STATUS_ACCESS_VIOLATION, STATUS_BUFFER_TOO_SMALL, STATUS_INVALID_HANDLE,
    STATUS_INVALID_PARAMETER, STATUS_NO_MORE_ENTRIES, STATUS_OBJECT_NAME_COLLISION,
    STATUS_OBJECT_NAME_EXISTS, STATUS_OBJECT_NAME_INVALID, STATUS_OBJECT_NAME_NOT_FOUND,
    STATUS_OBJECT_PATH_NOT_FOUND, STATUS_OBJECT_PATH_SYNTAX_BAD, STATUS_OBJECT_TYPE_MISMATCH,
    STATUS_SUCCESS,
};
use mpf_ntdll::om::{
    names_equal, validate_object_attributes, CreateOutcome, DirectoryQueryMode, DirectoryQueryScan,
    DirectoryQueryStatus, EntryKind, Namespace, ObjectAttributes, ObjectError, ObjectName,
    DIRECTORY_BASIC_INFORMATION_SIZE, OBJECT_ATTRIBUTES_SIZE, OBJECT_NAME_LENGTH_LIMIT,
    OBJ_CASE_INSENSITIVE, OBJ_OPENIF, OBJ_OPENLINK,
};

const DIR: EntryKind = EntryKind::Directory;
const MUTANT: EntryKind = EntryKind::Object(1);
const SYMBOLIC_LINK: EntryKind = EntryKind::SymbolicLink;
const EVENT: EntryKind = EntryKind::Object(2);
const DEAD_CONTEXT: usize = 0xdead_beef;
const QUERY_BUFFER_LENGTH: usize = 200;

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn name_of(units: &[u16]) -> ObjectName<'_> {
    ObjectName {
        length: u16::try_from(units.len() * 2).expect("test name fits in 16 bits"),
        buffer: units,
    }
}

fn create_at(
    ns: &mut Namespace,
    root: Option<&str>,
    name: &str,
    kind: EntryKind,
    flags: u32,
) -> Result<CreateOutcome, ObjectError> {
    let root_units = root.map(utf16);
    let name_units = utf16(name);
    let attrs = ObjectAttributes::new(Some(name_of(&name_units)), root_units.as_deref(), flags);
    ns.create(Some(&attrs), kind)
}

fn open_at(
    ns: &Namespace,
    root: Option<&str>,
    name: &str,
    kind: EntryKind,
    flags: u32,
) -> Result<Vec<u16>, ObjectError> {
    let root_units = root.map(utf16);
    let name_units = utf16(name);
    let attrs = ObjectAttributes::new(Some(name_of(&name_units)), root_units.as_deref(), flags);
    ns.open(Some(&attrs), kind)
}

fn create_symbolic_link_at(
    ns: &mut Namespace,
    name: &[u16],
    target: &[u16],
) -> Result<CreateOutcome, ObjectError> {
    let attrs = ObjectAttributes::new(Some(name_of(name)), None, 0);
    ns.create_symbolic_link(Some(&attrs), target)
}

fn create_link_chain(ns: &mut Namespace, prefix: &str, link_count: usize) -> Vec<u16> {
    let link_paths: Vec<Vec<u16>> = (0..link_count)
        .map(|path_index| utf16(&format!(r"\Links\{prefix}{path_index}")))
        .collect();
    let base_target = utf16(r"\BaseNamedObjects");
    for (link_index, link_path) in link_paths.iter().enumerate() {
        let link_target = match link_paths.get(link_index + 1) {
            Some(next_path) => next_path,
            None => &base_target,
        };
        assert_eq!(
            create_symbolic_link_at(ns, link_path, link_target),
            Ok(CreateOutcome::Created(link_path.to_vec())),
            "link {link_index} in a {link_count}-link chain should be created"
        );
    }
    link_paths
        .first()
        .expect("a link chain contains at least one link")
        .to_vec()
}

fn make_dir(ns: &mut Namespace, path: &str) {
    let outcome = create_at(ns, None, path, DIR, 0).expect("directory create succeeds");
    assert_eq!(outcome, CreateOutcome::Created(utf16(path)));
}

fn base_namespace() -> Namespace {
    let mut ns = Namespace::new();
    make_dir(&mut ns, r"\BaseNamedObjects");
    ns
}

fn sessions_namespace() -> Namespace {
    let mut ns = Namespace::new();
    make_dir(&mut ns, r"\Sessions");
    make_dir(&mut ns, r"\Sessions\1");
    make_dir(&mut ns, r"\Sessions\1\BaseNamedObjects");
    ns
}

#[test]
fn test_case_sensitive() {
    let mut ns = base_namespace();
    let path = r"\BaseNamedObjects\test";

    assert_eq!(
        create_at(&mut ns, None, path, MUTANT, 0),
        Ok(CreateOutcome::Created(utf16(path)))
    );
    assert_eq!(
        create_at(&mut ns, None, path, EVENT, 0),
        Err(ObjectError::NameCollision)
    );

    let upper = r"\BaseNamedObjects\Test";
    assert_eq!(
        create_at(&mut ns, None, upper, EVENT, 0),
        Ok(CreateOutcome::Created(utf16(upper)))
    );

    assert_eq!(
        open_at(
            &ns,
            None,
            r"\BaseNamedObjects\TEst",
            MUTANT,
            OBJ_CASE_INSENSITIVE
        ),
        Err(ObjectError::TypeMismatch)
    );

    let mixed = r"\BASENamedObjects\test";
    assert_eq!(
        create_at(&mut ns, None, mixed, MUTANT, OBJ_CASE_INSENSITIVE),
        Err(ObjectError::NameCollision)
    );
    assert_eq!(
        create_at(&mut ns, None, mixed, EVENT, OBJ_CASE_INSENSITIVE),
        Err(ObjectError::NameCollision)
    );

    assert_eq!(
        create_at(&mut ns, None, mixed, MUTANT, 0),
        Err(ObjectError::PathNotFound)
    );
}

#[test]
fn test_name_collisions() {
    let mut ns = base_namespace();

    assert_eq!(
        create_at(&mut ns, None, r"\", DIR, 0),
        Err(ObjectError::NameCollision)
    );

    let root_outcome = create_at(&mut ns, None, r"\", DIR, OBJ_OPENIF);
    assert_eq!(root_outcome, Ok(CreateOutcome::Existing(utf16(r"\"))));
    assert_eq!(
        root_outcome.map(|outcome| outcome.status()),
        Ok(STATUS_OBJECT_NAME_EXISTS)
    );

    assert_eq!(
        create_at(&mut ns, None, r"\", MUTANT, OBJ_OPENIF),
        Err(ObjectError::TypeMismatch)
    );

    let path = r"\BaseNamedObjects\om.c-test";
    assert_eq!(
        create_at(&mut ns, None, path, MUTANT, 0),
        Ok(CreateOutcome::Created(utf16(path)))
    );
    assert_eq!(
        create_at(&mut ns, None, path, MUTANT, OBJ_OPENIF),
        Ok(CreateOutcome::Existing(utf16(path)))
    );
    assert_eq!(
        create_at(&mut ns, None, path, EVENT, OBJ_OPENIF),
        Err(ObjectError::TypeMismatch)
    );
}

#[test]
fn test_symboliclink() {
    let mut ns = base_namespace();
    make_dir(&mut ns, r"\BaseNamedObjects\om.c-test");
    make_dir(&mut ns, r"\DosDevices");

    let link_path = r"\DosDevices\test_link";
    let link_target = utf16(r"\BaseNamedObjects");
    let target_object_path = r"\BaseNamedObjects\om.c-test\test_object";
    let path_through_link = r"\DosDevices\test_link\om.c-test\test_object";
    let link_name_units = utf16(link_path);
    let link_attrs = ObjectAttributes::new(Some(name_of(&link_name_units)), None, 0);
    let created_link = ns
        .create_symbolic_link(Some(&link_attrs), &link_target)
        .expect("creating a named link should succeed");
    assert_eq!(
        created_link,
        CreateOutcome::Created(utf16(link_path)),
        "Wine's named link create should store the link at its requested path"
    );
    assert_eq!(created_link.status(), STATUS_SUCCESS);

    assert_eq!(
        open_at(&ns, None, link_path, SYMBOLIC_LINK, 0),
        Ok(utf16(link_path)),
        "opening a symbolic-link object should return the link itself"
    );

    let opening_link_as_object_error = open_at(&ns, None, link_path, MUTANT, 0)
        .expect_err("opening a link to a directory as an object should mismatch types");
    assert_eq!(opening_link_as_object_error, ObjectError::TypeMismatch);
    assert_eq!(
        opening_link_as_object_error.status(),
        STATUS_OBJECT_TYPE_MISMATCH
    );

    let open_if_attrs = ObjectAttributes::new(Some(name_of(&link_name_units)), None, OBJ_OPENIF);
    let existing_link = ns
        .create_symbolic_link(Some(&open_if_attrs), &link_target)
        .expect("OBJ_OPENIF should find the existing symbolic link");
    assert_eq!(existing_link, CreateOutcome::Existing(utf16(link_path)));
    assert_eq!(existing_link.status(), STATUS_OBJECT_NAME_EXISTS);

    let duplicate_link_error = ns
        .create_symbolic_link(Some(&link_attrs), &link_target)
        .expect_err("creating an existing symbolic link without OBJ_OPENIF should collide");
    assert_eq!(duplicate_link_error, ObjectError::NameCollision);
    assert_eq!(duplicate_link_error.status(), STATUS_OBJECT_NAME_COLLISION);

    let empty_target_error = ns
        .create_symbolic_link(Some(&link_attrs), &[])
        .expect_err("Wine rejects a symbolic link with an empty target");
    assert_eq!(empty_target_error, ObjectError::InvalidParameter);
    assert_eq!(empty_target_error.status(), STATUS_INVALID_PARAMETER);

    let missing_target_error = ns
        .create(Some(&link_attrs), SYMBOLIC_LINK)
        .expect_err("a symbolic-link kind must be created with a target");
    assert_eq!(missing_target_error, ObjectError::InvalidParameter);
    assert_eq!(missing_target_error.status(), STATUS_INVALID_PARAMETER);

    let root_name_units = utf16(r"\");
    let root_open_if_attrs =
        ObjectAttributes::new(Some(name_of(&root_name_units)), None, OBJ_OPENIF);
    let directory_mismatch_error = ns
        .create_symbolic_link(Some(&root_open_if_attrs), &link_target)
        .expect_err("OBJ_OPENIF cannot return the root directory as a symbolic link");
    assert_eq!(directory_mismatch_error, ObjectError::TypeMismatch);
    assert_eq!(
        directory_mismatch_error.status(),
        STATUS_OBJECT_TYPE_MISMATCH
    );

    let created_through_link = create_at(&mut ns, None, path_through_link, MUTANT, 0)
        .expect("creating an object through one symbolic link should succeed");
    assert_eq!(
        created_through_link,
        CreateOutcome::Created(utf16(target_object_path))
    );
    assert_eq!(
        open_at(&ns, None, path_through_link, MUTANT, 0),
        Ok(utf16(target_object_path)),
        "opening through the link should resolve to the canonical target path"
    );

    let direct_target_collision = create_at(&mut ns, None, target_object_path, MUTANT, 0)
        .expect_err("the target object should be the same entry created through the link");
    assert_eq!(direct_target_collision, ObjectError::NameCollision);
    assert_eq!(
        direct_target_collision.status(),
        STATUS_OBJECT_NAME_COLLISION
    );

    let link_root_open_error = open_at(&ns, Some(link_path), r"om.c-test\test_object", MUTANT, 0)
        .expect_err("a symbolic-link handle is not a directory root");
    assert_eq!(link_root_open_error, ObjectError::TypeMismatch);
    assert_eq!(link_root_open_error.status(), STATUS_OBJECT_TYPE_MISMATCH);

    let link_root_create_error = create_at(
        &mut ns,
        Some(link_path),
        r"om.c-test\test_object",
        MUTANT,
        0,
    )
    .expect_err("a symbolic-link handle cannot be used to create a relative child");
    assert_eq!(link_root_create_error, ObjectError::TypeMismatch);
    assert_eq!(link_root_create_error.status(), STATUS_OBJECT_TYPE_MISMATCH);
}

#[test]
fn test_model_openlink_stops_final_symbolic_link_resolution() {
    let mut ns = base_namespace();
    let target_path = r"\BaseNamedObjects\openlink_target";
    let target_child_path = r"\BaseNamedObjects\openlink_target\child";
    let link_path = r"\BaseNamedObjects\openlink";
    make_dir(&mut ns, target_path);
    assert_eq!(
        create_at(&mut ns, None, target_child_path, MUTANT, 0),
        Ok(CreateOutcome::Created(utf16(target_child_path)))
    );

    let link_name_units = utf16(link_path);
    let link_attrs = ObjectAttributes::new(Some(name_of(&link_name_units)), None, 0);
    let link_target_units = utf16(target_path);
    assert_eq!(
        ns.create_symbolic_link(Some(&link_attrs), &link_target_units),
        Ok(CreateOutcome::Created(utf16(link_path)))
    );

    assert_eq!(
        open_at(&ns, None, link_path, DIR, 0),
        Ok(utf16(target_path)),
        "without OBJ_OPENLINK, opening the final link follows its target"
    );
    assert_eq!(
        open_at(&ns, None, link_path, SYMBOLIC_LINK, OBJ_OPENLINK),
        Ok(utf16(link_path)),
        "OBJ_OPENLINK opens the final symbolic-link object itself"
    );

    let openlink_type_error = open_at(&ns, None, link_path, DIR, OBJ_OPENLINK)
        .expect_err("OBJ_OPENLINK must not resolve the final link to satisfy another kind");
    assert_eq!(openlink_type_error, ObjectError::TypeMismatch);
    assert_eq!(openlink_type_error.status(), STATUS_OBJECT_TYPE_MISMATCH);

    assert_eq!(
        open_at(
            &ns,
            None,
            r"\BaseNamedObjects\openlink\child",
            MUTANT,
            OBJ_OPENLINK,
        ),
        Ok(utf16(target_child_path)),
        "OBJ_OPENLINK leaves a link with a remaining suffix as an intermediate component"
    );

    assert_eq!(
        create_at(&mut ns, None, link_path, DIR, OBJ_OPENIF),
        Ok(CreateOutcome::Existing(utf16(target_path))),
        "without OBJ_OPENLINK, create-if follows the link to the existing target"
    );
    let openlink_create_type_error =
        create_at(&mut ns, None, link_path, DIR, OBJ_OPENIF | OBJ_OPENLINK)
            .expect_err("OBJ_OPENLINK makes create-if compare the link's kind");
    assert_eq!(openlink_create_type_error, ObjectError::TypeMismatch);
    assert_eq!(
        openlink_create_type_error.status(),
        STATUS_OBJECT_TYPE_MISMATCH
    );
}

#[test]
fn test_model_symboliclink_resolution_follows_nested_links_and_stops_cycles() {
    let mut ns = base_namespace();
    make_dir(&mut ns, r"\Links");

    let first_link_path = r"\Links\first";
    let first_link_name = utf16(first_link_path);
    let first_link_attrs = ObjectAttributes::new(Some(name_of(&first_link_name)), None, 0);
    let first_link_target = utf16(r"\BaseNamedObjects");
    assert_eq!(
        ns.create_symbolic_link(Some(&first_link_attrs), &first_link_target),
        Ok(CreateOutcome::Created(utf16(first_link_path))),
        "the first named link should be created"
    );

    let second_link_path = r"\Links\second";
    let second_link_name = utf16(second_link_path);
    let second_link_attrs = ObjectAttributes::new(Some(name_of(&second_link_name)), None, 0);
    assert_eq!(
        ns.create_symbolic_link(Some(&second_link_attrs), &first_link_name),
        Ok(CreateOutcome::Created(utf16(second_link_path))),
        "a link can target another symbolic link"
    );
    assert_eq!(
        open_at(&ns, None, second_link_path, DIR, 0),
        Ok(utf16(r"\BaseNamedObjects")),
        "Wine resolves nested absolute symbolic-link targets"
    );

    let cycle_link_path = r"\Links\cycle";
    let cycle_link_name = utf16(cycle_link_path);
    let cycle_link_attrs = ObjectAttributes::new(Some(name_of(&cycle_link_name)), None, 0);
    let cycle_target = utf16(cycle_link_path);
    assert_eq!(
        ns.create_symbolic_link(Some(&cycle_link_attrs), &cycle_target),
        Ok(CreateOutcome::Created(utf16(cycle_link_path))),
        "the namespace can store a self-referential symbolic link"
    );
    let cycle_error = open_at(&ns, None, cycle_link_path, DIR, 0)
        .expect_err("Wine's link-depth guard rejects a cyclic target chain");
    assert_eq!(cycle_error, ObjectError::InvalidParameter);
    assert_eq!(cycle_error.status(), STATUS_INVALID_PARAMETER);
}

#[test]
fn test_model_openlink_applies_to_nested_target_before_suffix_lookup() {
    let mut ns = base_namespace();
    make_dir(&mut ns, r"\Links");
    make_dir(&mut ns, r"\BaseNamedObjects\nested_target");
    make_dir(&mut ns, r"\BaseNamedObjects\nested_target\subdir");

    let target_child = r"\BaseNamedObjects\nested_target\child";
    assert_eq!(
        create_at(&mut ns, None, target_child, MUTANT, 0),
        Ok(CreateOutcome::Created(utf16(target_child)))
    );
    let nested_target_child = r"\BaseNamedObjects\nested_target\subdir\leaf";
    assert_eq!(
        create_at(&mut ns, None, nested_target_child, MUTANT, 0),
        Ok(CreateOutcome::Created(utf16(nested_target_child)))
    );

    let inner_link_path = utf16(r"\Links\inner");
    let inner_target = utf16(r"\BaseNamedObjects\nested_target");
    assert_eq!(
        create_symbolic_link_at(&mut ns, &inner_link_path, &inner_target),
        Ok(CreateOutcome::Created(inner_link_path.clone()))
    );
    let outer_link_path = utf16(r"\Links\outer");
    assert_eq!(
        create_symbolic_link_at(&mut ns, &outer_link_path, &inner_link_path),
        Ok(CreateOutcome::Created(outer_link_path))
    );

    assert_eq!(
        open_at(&ns, None, r"\Links\outer\child", MUTANT, OBJ_OPENLINK),
        Ok(utf16(target_child)),
        "OBJ_OPENLINK leaves the target's final link intact until the original suffix resumes"
    );

    let outer_intermediate_target_path = utf16(r"\Links\outer_intermediate_target");
    let outer_intermediate_target = utf16(r"\Links\inner\subdir");
    assert_eq!(
        create_symbolic_link_at(
            &mut ns,
            &outer_intermediate_target_path,
            &outer_intermediate_target,
        ),
        Ok(CreateOutcome::Created(outer_intermediate_target_path))
    );
    assert_eq!(
        open_at(
            &ns,
            None,
            r"\Links\outer_intermediate_target\leaf",
            MUTANT,
            OBJ_OPENLINK,
        ),
        Ok(utf16(nested_target_child)),
        "OBJ_OPENLINK does not block an intermediate link in the separately resolved target"
    );
}

#[test]
fn test_model_symboliclink_resolution_matches_wine_link_limit() {
    let mut ns = base_namespace();
    make_dir(&mut ns, r"\Links");

    let accepted_chain = create_link_chain(&mut ns, "accepted_", 32);
    let accepted_attrs = ObjectAttributes::new(Some(name_of(&accepted_chain)), None, 0);
    assert_eq!(
        ns.open(Some(&accepted_attrs), DIR),
        Ok(utf16(r"\BaseNamedObjects")),
        "Wine accepts a chain of exactly 32 symbolic-link expansions"
    );

    let rejected_chain = create_link_chain(&mut ns, "rejected_", 33);
    let rejected_attrs = ObjectAttributes::new(Some(name_of(&rejected_chain)), None, 0);
    let depth_error = ns
        .open(Some(&rejected_attrs), DIR)
        .expect_err("Wine rejects the 33rd nested symbolic-link expansion");
    assert_eq!(depth_error, ObjectError::InvalidParameter);
    assert_eq!(depth_error.status(), STATUS_INVALID_PARAMETER);
}

#[test]
fn test_model_symboliclink_dangling_final_target_is_path_not_found() {
    let mut ns = base_namespace();
    make_dir(&mut ns, r"\Links");

    let dangling_link_path = r"\Links\dangling";
    let dangling_link_name = utf16(dangling_link_path);
    let dangling_target_path = r"\BaseNamedObjects\missing_target";
    let dangling_target = utf16(dangling_target_path);
    assert_eq!(
        create_symbolic_link_at(&mut ns, &dangling_link_name, &dangling_target),
        Ok(CreateOutcome::Created(dangling_link_name))
    );

    let open_error = open_at(&ns, None, dangling_link_path, DIR, 0)
        .expect_err("opening a link with an unresolved final target must report PATH_NOT_FOUND");
    assert_eq!(open_error, ObjectError::PathNotFound);
    assert_eq!(open_error.status(), STATUS_OBJECT_PATH_NOT_FOUND);

    let create_error = create_at(&mut ns, None, dangling_link_path, EVENT, 0)
        .expect_err("creating through a dangling final link must not create its target");
    assert_eq!(create_error, ObjectError::PathNotFound);
    assert_eq!(create_error.status(), STATUS_OBJECT_PATH_NOT_FOUND);
    assert_eq!(
        open_at(&ns, None, dangling_target_path, EVENT, 0),
        Err(ObjectError::NameNotFound),
        "a failed create through the link must leave its target absent"
    );
    assert_eq!(
        create_at(&mut ns, None, r"\Links\dangling\child", EVENT, 0),
        Err(ObjectError::PathNotFound),
        "Wine rejects an unresolved target before continuing the original suffix"
    );
}

#[test]
fn test_model_symboliclink_relative_target_is_path_syntax_bad() {
    let mut ns = base_namespace();
    make_dir(&mut ns, r"\Links");

    let relative_link_path = utf16(r"\Links\relative");
    let relative_target = utf16("BaseNamedObjects");
    assert_eq!(
        create_symbolic_link_at(&mut ns, &relative_link_path, &relative_target),
        Ok(CreateOutcome::Created(relative_link_path.clone()))
    );
    let target_error = open_at(&ns, None, r"\Links\relative", DIR, 0)
        .expect_err("Wine resolves symbolic-link targets from the namespace root");
    assert_eq!(target_error, ObjectError::PathSyntaxBad);
    assert_eq!(target_error.status(), STATUS_OBJECT_PATH_SYNTAX_BAD);
}

#[test]
fn test_model_symboliclink_missing_target_intermediate_is_path_not_found() {
    let mut ns = base_namespace();
    make_dir(&mut ns, r"\Links");

    let broken_link_path = r"\Links\broken";
    let broken_link_name = utf16(broken_link_path);
    let broken_link_attrs = ObjectAttributes::new(Some(name_of(&broken_link_name)), None, 0);
    let missing_target = utf16(r"\Missing\child");
    ns.create_symbolic_link(Some(&broken_link_attrs), &missing_target)
        .expect("creating a link to a missing target should succeed");

    let missing_target_error = open_at(&ns, None, broken_link_path, DIR, 0)
        .expect_err("a missing intermediate target element should fail resolution");
    assert_eq!(missing_target_error, ObjectError::PathNotFound);
    assert_eq!(missing_target_error.status(), STATUS_OBJECT_PATH_NOT_FOUND);
}

#[test]
fn test_query_directory() {
    let mut ns = base_namespace();
    let directory_path = r"\BaseNamedObjects\winetest";
    make_dir(&mut ns, directory_path);
    let directory_units = utf16(directory_path);

    for (mode, empty_buffer_length) in [
        (DirectoryQueryMode::SingleEntry, 0),
        (DirectoryQueryMode::AllEntries, 0),
        (DirectoryQueryMode::SingleEntry, QUERY_BUFFER_LENGTH),
        (DirectoryQueryMode::AllEntries, QUERY_BUFFER_LENGTH),
    ] {
        let empty_result = ns
            .query_directory(
                &directory_units,
                DEAD_CONTEXT,
                DirectoryQueryScan::Restart,
                mode,
                empty_buffer_length,
            )
            .expect("querying an empty directory should return a status result");
        assert_eq!(
            empty_result.status,
            DirectoryQueryStatus::NoMoreEntries,
            "an empty directory has no entries for {mode:?} with {empty_buffer_length} bytes"
        );
        assert_eq!(empty_result.status.status(), STATUS_NO_MORE_ENTRIES);
        assert_eq!(
            empty_result.context, DEAD_CONTEXT,
            "an empty query must preserve the caller's context"
        );
        assert_eq!(
            empty_result.return_length, DIRECTORY_BASIC_INFORMATION_SIZE,
            "an empty query reports the terminator record size"
        );
        assert!(
            empty_result.entries.is_empty(),
            "an empty directory query must not return entries"
        );
    }

    let telamon_path = r"\BaseNamedObjects\winetest\Telamon";
    let oileus_path = r"\BaseNamedObjects\winetest\Oileus";
    let created_telamon = create_at(&mut ns, None, telamon_path, MUTANT, 0)
        .expect("creating the first directory child should succeed");
    assert_eq!(created_telamon, CreateOutcome::Created(utf16(telamon_path)));
    let created_oileus = create_at(&mut ns, None, oileus_path, MUTANT, 0)
        .expect("creating the second directory child should succeed");
    assert_eq!(created_oileus, CreateOutcome::Created(utf16(oileus_path)));

    let first_single = ns
        .query_directory(
            &directory_units,
            DEAD_CONTEXT,
            DirectoryQueryScan::Restart,
            DirectoryQueryMode::SingleEntry,
            QUERY_BUFFER_LENGTH,
        )
        .expect("a single-entry query should return the first child");
    assert_eq!(first_single.status, DirectoryQueryStatus::Success);
    assert_eq!(first_single.status.status(), STATUS_SUCCESS);
    assert_eq!(first_single.context, 1);
    assert_eq!(first_single.entries.len(), 1);
    let first_record = first_single
        .entries
        .first()
        .expect("the successful single-entry result has one record");
    assert_eq!(first_record.kind, MUTANT);
    let oileus_name = utf16("Oileus");
    let telamon_name = utf16("Telamon");
    assert!(
        first_record.name == oileus_name || first_record.name == telamon_name,
        "the first result must preserve one of Wine's accepted stored names"
    );
    let first_name = first_record.name.clone();
    let second_name = if first_name == oileus_name {
        telamon_name
    } else {
        oileus_name
    };
    assert!(
        first_single.return_length > DIRECTORY_BASIC_INFORMATION_SIZE
            && first_single.return_length < QUERY_BUFFER_LENGTH,
        "the first record and terminator fit in the supplied buffer"
    );

    let second_single = ns
        .query_directory(
            &directory_units,
            first_single.context,
            DirectoryQueryScan::Continue,
            DirectoryQueryMode::SingleEntry,
            QUERY_BUFFER_LENGTH,
        )
        .expect("continuing a single-entry query should return the second child");
    assert_eq!(second_single.status, DirectoryQueryStatus::Success);
    assert_eq!(second_single.context, 2);
    assert_eq!(second_single.entries.len(), 1);
    let second_record = second_single
        .entries
        .first()
        .expect("the continued query has one record");
    assert_eq!(second_record.name, second_name);
    assert_eq!(second_record.kind, MUTANT);

    let exhausted_single = ns
        .query_directory(
            &directory_units,
            second_single.context,
            DirectoryQueryScan::Continue,
            DirectoryQueryMode::SingleEntry,
            QUERY_BUFFER_LENGTH,
        )
        .expect("querying after the final child should return no-more-entries");
    assert_eq!(exhausted_single.status, DirectoryQueryStatus::NoMoreEntries);
    assert_eq!(exhausted_single.context, second_single.context);
    assert_eq!(
        exhausted_single.return_length,
        DIRECTORY_BASIC_INFORMATION_SIZE
    );

    let restarted_single = ns
        .query_directory(
            &directory_units,
            second_single.context,
            DirectoryQueryScan::Restart,
            DirectoryQueryMode::SingleEntry,
            QUERY_BUFFER_LENGTH,
        )
        .expect("restart should return the first child again");
    assert_eq!(restarted_single.status, DirectoryQueryStatus::Success);
    assert_eq!(restarted_single.context, 1);
    assert_eq!(
        restarted_single
            .entries
            .first()
            .expect("restart returns one record")
            .name,
        first_name
    );
    let one_entry_required = restarted_single.return_length;

    for single_buffer_length in [0, one_entry_required - 1] {
        let single_too_small = ns
            .query_directory(
                &directory_units,
                DEAD_CONTEXT,
                DirectoryQueryScan::Restart,
                DirectoryQueryMode::SingleEntry,
                single_buffer_length,
            )
            .expect("an undersized single-entry query returns a status result");
        assert_eq!(
            single_too_small.status,
            DirectoryQueryStatus::BufferTooSmall
        );
        assert_eq!(single_too_small.status.status(), STATUS_BUFFER_TOO_SMALL);
        assert_eq!(single_too_small.context, DEAD_CONTEXT);
        assert_eq!(single_too_small.return_length, one_entry_required);
        assert!(
            single_too_small.entries.is_empty(),
            "an incomplete single record must not be returned"
        );
    }

    let all_entries = ns
        .query_directory(
            &directory_units,
            DEAD_CONTEXT,
            DirectoryQueryScan::Restart,
            DirectoryQueryMode::AllEntries,
            QUERY_BUFFER_LENGTH,
        )
        .expect("a large all-entry buffer should return both children");
    assert_eq!(all_entries.status, DirectoryQueryStatus::Success);
    assert_eq!(all_entries.context, 2);
    assert_eq!(all_entries.entries.len(), 2);
    let first_all_record = all_entries
        .entries
        .first()
        .expect("the all-entry result starts with the first observed name");
    let second_all_record = all_entries
        .entries
        .get(1)
        .expect("the all-entry result contains the second name");
    assert_eq!(first_all_record.name, first_name);
    assert_eq!(first_all_record.kind, MUTANT);
    assert_eq!(second_all_record.name, second_name);
    assert_eq!(second_all_record.kind, MUTANT);
    let all_entries_required = all_entries.return_length;
    assert!(
        all_entries_required > one_entry_required && all_entries_required < QUERY_BUFFER_LENGTH,
        "both complete records fit, but require more space than one record"
    );

    let partial_page = ns
        .query_directory(
            &directory_units,
            DEAD_CONTEXT,
            DirectoryQueryScan::Restart,
            DirectoryQueryMode::AllEntries,
            all_entries_required - 1,
        )
        .expect("a buffer that fits only the first record returns a partial page");
    assert_eq!(partial_page.status, DirectoryQueryStatus::MoreEntries);
    assert_eq!(partial_page.status.status(), 0x0000_0105_i32);
    assert_eq!(partial_page.context, 1);
    assert!(
        partial_page.return_length > 0 && partial_page.return_length < all_entries_required,
        "a partial page reports the bytes used by its complete record"
    );
    assert_eq!(partial_page.entries.len(), 1);
    assert_eq!(
        partial_page
            .entries
            .first()
            .expect("the partial page contains its first complete entry")
            .name,
        first_name
    );

    for multiple_buffer_length in [DIRECTORY_BASIC_INFORMATION_SIZE, 0] {
        let no_record_fits = ns
            .query_directory(
                &directory_units,
                DEAD_CONTEXT,
                DirectoryQueryScan::Restart,
                DirectoryQueryMode::AllEntries,
                multiple_buffer_length,
            )
            .expect("an undersized all-entry query returns a partial status");
        assert_eq!(no_record_fits.status, DirectoryQueryStatus::MoreEntries);
        assert_eq!(no_record_fits.status.status(), 0x0000_0105_i32);
        assert_eq!(no_record_fits.context, 0);
        assert_eq!(
            no_record_fits.return_length,
            DIRECTORY_BASIC_INFORMATION_SIZE
        );
        assert!(
            no_record_fits.entries.is_empty(),
            "no incomplete record is included in a partial page"
        );
    }

    let continued_all = ns
        .query_directory(
            &directory_units,
            1,
            DirectoryQueryScan::Continue,
            DirectoryQueryMode::AllEntries,
            QUERY_BUFFER_LENGTH,
        )
        .expect("an all-entry continuation should return the remaining child");
    assert_eq!(continued_all.status, DirectoryQueryStatus::Success);
    assert_eq!(continued_all.context, 2);
    assert_eq!(continued_all.entries.len(), 1);
    assert_eq!(
        continued_all
            .entries
            .first()
            .expect("the continuation has one remaining record")
            .name,
        second_name
    );
}

#[test]
fn test_model_query_directory_rejects_missing_and_non_directory_paths() {
    let mut ns = base_namespace();
    let missing_path = utf16(r"\BaseNamedObjects\missing");
    let missing_error = ns
        .query_directory(
            &missing_path,
            0,
            DirectoryQueryScan::Restart,
            DirectoryQueryMode::SingleEntry,
            QUERY_BUFFER_LENGTH,
        )
        .expect_err("querying a missing directory path should report an invalid handle");
    assert_eq!(missing_error, ObjectError::InvalidHandle);
    assert_eq!(missing_error.status(), STATUS_INVALID_HANDLE);

    let object_path = r"\BaseNamedObjects\object";
    create_at(&mut ns, None, object_path, MUTANT, 0)
        .expect("creating an object for a non-directory query should succeed");
    let object_path_units = utf16(object_path);
    let non_directory_error = ns
        .query_directory(
            &object_path_units,
            0,
            DirectoryQueryScan::Restart,
            DirectoryQueryMode::SingleEntry,
            QUERY_BUFFER_LENGTH,
        )
        .expect_err("an object cannot be enumerated as a directory");
    assert_eq!(non_directory_error, ObjectError::TypeMismatch);
    assert_eq!(non_directory_error.status(), STATUS_OBJECT_TYPE_MISMATCH);
}

#[test]
fn test_model_query_directory_reports_direct_symbolic_links() {
    let mut ns = base_namespace();
    make_dir(&mut ns, r"\Links");

    let link_path = r"\Links\target";
    let link_path_units = utf16(link_path);
    let link_attrs = ObjectAttributes::new(Some(name_of(&link_path_units)), None, 0);
    let link_target = utf16(r"\BaseNamedObjects");
    ns.create_symbolic_link(Some(&link_attrs), &link_target)
        .expect("creating a child link should succeed");

    let links_directory = utf16(r"\Links");
    let direct_entry_result = ns
        .query_directory(
            &links_directory,
            0,
            DirectoryQueryScan::Restart,
            DirectoryQueryMode::AllEntries,
            QUERY_BUFFER_LENGTH,
        )
        .expect("enumerating the parent should report its stored link");
    assert_eq!(direct_entry_result.status, DirectoryQueryStatus::Success);
    let direct_link_entry = direct_entry_result
        .entries
        .first()
        .expect("the parent contains one direct symbolic-link entry");
    assert_eq!(direct_link_entry.name, utf16("target"));
    assert_eq!(direct_link_entry.kind, SYMBOLIC_LINK);

    let link_directory_error = ns
        .query_directory(
            &link_path_units,
            0,
            DirectoryQueryScan::Restart,
            DirectoryQueryMode::AllEntries,
            QUERY_BUFFER_LENGTH,
        )
        .expect_err("querying a symbolic link as a directory must not follow its target");
    assert_eq!(link_directory_error, ObjectError::TypeMismatch);
    assert_eq!(link_directory_error.status(), STATUS_OBJECT_TYPE_MISMATCH);
}

#[test]
fn test_directory() {
    let mut ns = base_namespace();
    let no_name = ObjectAttributes::new(None, None, 0);

    assert_eq!(ns.create(Some(&no_name), DIR), Ok(CreateOutcome::Anonymous));
    assert_eq!(
        ns.open(Some(&no_name), DIR),
        Err(ObjectError::PathSyntaxBad)
    );

    assert_eq!(
        create_at(&mut ns, None, "", DIR, 0),
        Ok(CreateOutcome::Anonymous)
    );
    assert_eq!(
        open_at(&ns, None, "", DIR, 0),
        Err(ObjectError::PathSyntaxBad)
    );

    assert_eq!(
        open_at(&ns, None, "BaseNamedObjects", DIR, 0),
        Err(ObjectError::PathSyntaxBad)
    );

    assert_eq!(
        create_at(&mut ns, None, r"\BaseNamedObjects\", DIR, 0),
        Err(ObjectError::NameInvalid)
    );
    assert_eq!(
        open_at(&ns, None, r"\BaseNamedObjects\", DIR, 0),
        Err(ObjectError::NameInvalid)
    );

    assert_eq!(
        create_at(&mut ns, None, r"\\BaseNamedObjects", DIR, 0),
        Err(ObjectError::NameInvalid)
    );

    assert_eq!(
        create_at(&mut ns, None, r"\BaseNamedObjects\\om.c-test", DIR, 0),
        Err(ObjectError::NameInvalid)
    );

    assert_eq!(
        create_at(&mut ns, None, r"\BaseNamedObjects\om.c-test\", DIR, 0),
        Err(ObjectError::PathNotFound)
    );
    assert_eq!(
        open_at(&ns, None, r"\BaseNamedObjects\om.c-test\", DIR, 0),
        Err(ObjectError::PathNotFound)
    );

    let root = Some(r"\BaseNamedObjects");
    assert_eq!(
        create_at(&mut ns, root, "", DIR, 0),
        Ok(CreateOutcome::Anonymous)
    );
    assert_eq!(
        open_at(&ns, root, "", DIR, 0),
        Ok(utf16(r"\BaseNamedObjects"))
    );

    assert_eq!(
        create_at(&mut ns, root, r"\", DIR, 0),
        Err(ObjectError::PathSyntaxBad)
    );
    assert_eq!(
        open_at(&ns, root, r"\", DIR, 0),
        Err(ObjectError::PathSyntaxBad)
    );
    assert_eq!(
        create_at(&mut ns, root, r"\om.c-test", DIR, 0),
        Err(ObjectError::PathSyntaxBad)
    );
    assert_eq!(
        open_at(&ns, root, r"\om.c-test\", DIR, 0),
        Err(ObjectError::PathSyntaxBad)
    );
    assert_eq!(
        create_at(&mut ns, root, r"om.c-test\", DIR, 0),
        Err(ObjectError::PathNotFound)
    );

    let child = r"\BaseNamedObjects\om.c-test";
    assert_eq!(
        create_at(&mut ns, root, "om.c-test", DIR, 0),
        Ok(CreateOutcome::Created(utf16(child)))
    );
    assert_eq!(open_at(&ns, root, "om.c-test", DIR, 0), Ok(utf16(child)));

    let root_units = root.map(utf16);
    let null_name = ObjectAttributes::new(None, root_units.as_deref(), 0);
    assert_eq!(
        ns.create(Some(&null_name), DIR),
        Err(ObjectError::NameInvalid)
    );
    assert_eq!(
        ns.open(Some(&null_name), DIR),
        Err(ObjectError::NameInvalid)
    );
    assert_eq!(
        validate_object_attributes(Some(&null_name)),
        Err(ObjectError::NameInvalid)
    );
}

#[test]
fn test_name_limits() {
    let mut ns = base_namespace();

    for length in 0..=96u32 {
        let attrs = ObjectAttributes {
            length,
            root_directory: None,
            object_name: None,
            attributes: 0,
        };
        if length == OBJECT_ATTRIBUTES_SIZE {
            assert_eq!(
                ns.create(Some(&attrs), DIR),
                Ok(CreateOutcome::Anonymous),
                "length {length}"
            );
            assert_eq!(validate_object_attributes(Some(&attrs)), Ok(()));
        } else {
            assert_eq!(
                ns.create(Some(&attrs), DIR),
                Err(ObjectError::InvalidParameter),
                "length {length}"
            );
            assert_eq!(
                validate_object_attributes(Some(&attrs)),
                Err(ObjectError::InvalidParameter),
                "length {length}"
            );
        }
    }

    let odd_units = [u16::from(b'a'); 34];
    let odd = ObjectAttributes::new(
        Some(ObjectName {
            length: 67,
            buffer: &odd_units,
        }),
        None,
        0,
    );
    assert_eq!(
        validate_object_attributes(Some(&odd)),
        Err(ObjectError::NameInvalid)
    );
    assert_eq!(ns.create(Some(&odd), DIR), Err(ObjectError::NameInvalid));

    let root = utf16(r"\BaseNamedObjects");
    let long_units = vec![u16::from(b'a'); 32766];
    let long_attrs = ObjectAttributes::new(Some(name_of(&long_units)), Some(root.as_slice()), 0);
    let expected_long = [root.as_slice(), &[0x005C], long_units.as_slice()].concat();
    assert_eq!(
        ns.create(Some(&long_attrs), DIR),
        Ok(CreateOutcome::Created(expected_long))
    );

    let limit_units = vec![u16::from(b'a'); 32767];
    let limit_attrs = ObjectAttributes::new(Some(name_of(&limit_units)), Some(root.as_slice()), 0);
    assert_eq!(
        ns.create(Some(&limit_attrs), DIR),
        Err(ObjectError::NameInvalid)
    );
    assert_eq!(OBJECT_NAME_LENGTH_LIMIT, 65534);

    let short_units = [u16::from(b'a'); 2];
    let past_end = ObjectAttributes::new(
        Some(ObjectName {
            length: 8,
            buffer: &short_units,
        }),
        None,
        0,
    );
    assert_eq!(
        validate_object_attributes(Some(&past_end)),
        Err(ObjectError::AccessViolation)
    );
    assert_eq!(
        ns.create(Some(&past_end), DIR),
        Err(ObjectError::AccessViolation)
    );
}

#[test]
fn test_null_in_object_name() {
    let mut ns = sessions_namespace();
    let path = r"\Sessions\1\BaseNamedObjects\wine_test";
    let terminated = "\\Sessions\\1\\BaseNamedObjects\\wine_test\0";
    let embedded = "\\Sessions\\1\\BaseNamedObjects\\wine\0test";

    assert_eq!(
        create_at(&mut ns, None, path, MUTANT, 0),
        Ok(CreateOutcome::Created(utf16(path)))
    );
    assert_eq!(open_at(&ns, None, path, MUTANT, 0), Ok(utf16(path)));
    assert_eq!(
        open_at(&ns, None, terminated, MUTANT, 0),
        Err(ObjectError::NameNotFound)
    );

    assert_eq!(
        create_at(&mut ns, None, terminated, MUTANT, 0),
        Ok(CreateOutcome::Created(utf16(terminated)))
    );
    assert_eq!(
        open_at(&ns, None, terminated, MUTANT, 0),
        Ok(utf16(terminated))
    );

    assert_eq!(
        create_at(&mut ns, None, embedded, MUTANT, 0),
        Ok(CreateOutcome::Created(utf16(embedded)))
    );
    assert_eq!(open_at(&ns, None, embedded, MUTANT, 0), Ok(utf16(embedded)));
}

#[test]
fn test_model_create_under_object_parent_is_path_not_found() {
    let mut ns = base_namespace();
    assert_eq!(
        create_at(&mut ns, None, r"\BaseNamedObjects\Obj", MUTANT, 0),
        Ok(CreateOutcome::Created(utf16(r"\BaseNamedObjects\Obj")))
    );
    assert_eq!(
        create_at(&mut ns, None, r"\BaseNamedObjects\Obj\x", EVENT, 0),
        Err(ObjectError::PathNotFound)
    );
}

#[test]
fn test_model_create_relative_name_with_non_directory_root_is_type_mismatch() {
    let mut ns = base_namespace();
    let root = r"\BaseNamedObjects\Obj";
    create_at(&mut ns, None, root, MUTANT, 0).expect("object create succeeds");

    let error = create_at(&mut ns, Some(root), "child", DIR, 0)
        .expect_err("a non-directory root cannot be used to create a relative child");
    assert_eq!(error, ObjectError::TypeMismatch);
    assert_eq!(error.status(), STATUS_OBJECT_TYPE_MISMATCH);
}

#[test]
fn test_model_open_below_object_is_name_not_found() {
    let mut ns = base_namespace();
    create_at(&mut ns, None, r"\BaseNamedObjects\Obj", MUTANT, 0).expect("object create succeeds");
    assert_eq!(
        open_at(&ns, None, r"\BaseNamedObjects\Obj\x", MUTANT, 0),
        Err(ObjectError::NameNotFound)
    );
}

#[test]
fn test_model_open_relative_name_with_non_directory_root_is_type_mismatch() {
    let mut ns = base_namespace();
    let root = r"\BaseNamedObjects\Obj";
    create_at(&mut ns, None, root, MUTANT, 0).expect("object create succeeds");

    let error = open_at(&ns, Some(root), "child", DIR, 0)
        .expect_err("a non-directory root cannot be used to resolve a relative name");
    assert_eq!(error, ObjectError::TypeMismatch);
    assert_eq!(error.status(), STATUS_OBJECT_TYPE_MISMATCH);
}

#[test]
fn test_model_missing_intermediate_element_is_path_not_found() {
    let mut ns = base_namespace();
    assert_eq!(
        create_at(&mut ns, None, r"\Missing\x", DIR, 0),
        Err(ObjectError::PathNotFound)
    );
    assert_eq!(
        open_at(&ns, None, r"\Missing\x", DIR, 0),
        Err(ObjectError::PathNotFound)
    );
}

#[test]
fn test_model_empty_name_with_object_root_is_type_mismatch() {
    let mut ns = base_namespace();
    let root = r"\BaseNamedObjects\Obj";
    create_at(&mut ns, None, root, MUTANT, 0).expect("object create succeeds");

    assert_eq!(
        open_at(&ns, Some(root), "", MUTANT, 0),
        Err(ObjectError::TypeMismatch)
    );
    assert_eq!(
        open_at(&ns, Some(root), "", DIR, 0),
        Err(ObjectError::TypeMismatch)
    );
    assert_eq!(
        create_at(&mut ns, Some(root), "", MUTANT, 0),
        Ok(CreateOutcome::Anonymous)
    );
}

#[test]
fn test_model_missing_root_is_invalid_handle() {
    let mut ns = base_namespace();
    let missing = Some(r"\Nope");
    assert_eq!(
        open_at(&ns, missing, "x", DIR, 0),
        Err(ObjectError::InvalidHandle)
    );
    assert_eq!(
        create_at(&mut ns, missing, "x", DIR, 0),
        Err(ObjectError::InvalidHandle)
    );
    assert_eq!(
        open_at(&ns, missing, "", DIR, 0),
        Err(ObjectError::InvalidHandle)
    );
}

#[test]
fn test_model_trailing_separator_after_object_opens_object() {
    // `directory_lookup_name` skips the trailing separator and leaves an empty
    // remainder. The object has no `lookup_name`, so the remainder is not an error.
    let mut ns = base_namespace();
    create_at(&mut ns, None, r"\BaseNamedObjects\Obj", MUTANT, 0).expect("object create succeeds");
    assert_eq!(
        open_at(&ns, None, r"\BaseNamedObjects\Obj\", MUTANT, 0),
        Ok(utf16(r"\BaseNamedObjects\Obj"))
    );
}

#[test]
fn test_model_case_insensitive_open_returns_stored_spelling() {
    let mut ns = base_namespace();
    create_at(&mut ns, None, r"\BaseNamedObjects\Test", EVENT, 0).expect("create succeeds");
    assert_eq!(
        open_at(
            &ns,
            None,
            r"\BASENamedObjects\TEST",
            EVENT,
            OBJ_CASE_INSENSITIVE
        ),
        Ok(utf16(r"\BaseNamedObjects\Test"))
    );
}

#[test]
fn test_model_open_missing_name_is_name_not_found() {
    let ns = base_namespace();
    assert_eq!(
        open_at(&ns, None, r"\BaseNamedObjects\absent", EVENT, 0),
        Err(ObjectError::NameNotFound)
    );
}

#[test]
fn test_model_root_directory_handle_can_create_child() {
    let mut ns = Namespace::new();
    assert_eq!(
        create_at(&mut ns, Some(r"\"), "child", EVENT, 0),
        Ok(CreateOutcome::Created(utf16(r"\child"))),
        "the root directory handle should allow creating a child"
    );
}

#[test]
fn test_model_root_always_exists() {
    let ns = Namespace::new();
    assert_eq!(open_at(&ns, None, r"\", DIR, 0), Ok(utf16(r"\")));
    assert_eq!(
        open_at(&ns, None, r"\", EVENT, 0),
        Err(ObjectError::TypeMismatch)
    );
}

#[test]
fn test_model_none_attributes_are_invalid_parameter() {
    let mut ns = Namespace::new();
    assert_eq!(
        validate_object_attributes(None),
        Err(ObjectError::InvalidParameter)
    );
    assert_eq!(ns.open(None, DIR), Err(ObjectError::InvalidParameter));
    assert_eq!(ns.create(None, DIR), Ok(CreateOutcome::Anonymous));
}

#[test]
fn test_model_unknown_attribute_bits_are_ignored() {
    let mut ns = base_namespace();
    assert_eq!(
        create_at(&mut ns, None, r"\BaseNamedObjects\bits", EVENT, 0x8000_0000),
        Ok(CreateOutcome::Created(utf16(r"\BaseNamedObjects\bits")))
    );
}

#[test]
fn test_model_names_equal() {
    assert!(names_equal(&utf16("abc"), &utf16("abc"), false));
    assert!(!names_equal(&utf16("abc"), &utf16("ABC"), false));
    assert!(names_equal(&utf16("abc"), &utf16("ABC"), true));
    assert!(names_equal(&utf16("a1"), &utf16("A1"), true));
    assert!(!names_equal(&utf16("abc"), &utf16("abcd"), true));
    assert!(names_equal(&utf16("\u{e9}"), &utf16("\u{c9}"), true));
    assert!(!names_equal(&[0x00F7], &[0x00D7], true));
}

#[test]
fn test_model_object_error_status_and_display() {
    let cases = [
        (ObjectError::InvalidParameter, STATUS_INVALID_PARAMETER),
        (ObjectError::NameInvalid, STATUS_OBJECT_NAME_INVALID),
        (ObjectError::PathSyntaxBad, STATUS_OBJECT_PATH_SYNTAX_BAD),
        (ObjectError::PathNotFound, STATUS_OBJECT_PATH_NOT_FOUND),
        (ObjectError::NameNotFound, STATUS_OBJECT_NAME_NOT_FOUND),
        (ObjectError::NameCollision, STATUS_OBJECT_NAME_COLLISION),
        (ObjectError::TypeMismatch, STATUS_OBJECT_TYPE_MISMATCH),
        (ObjectError::AccessViolation, STATUS_ACCESS_VIOLATION),
        (ObjectError::InvalidHandle, STATUS_INVALID_HANDLE),
    ];
    for (error, status) in cases {
        assert_eq!(error.status(), status, "{error:?}");
        let as_error: &dyn std::error::Error = &error;
        assert!(!as_error.to_string().is_empty(), "{error:?}");
    }
    assert_eq!(STATUS_OBJECT_PATH_SYNTAX_BAD, 0xC000_003B_u32.cast_signed());
}

#[test]
fn test_model_create_outcome_status() {
    assert_eq!(CreateOutcome::Anonymous.status(), STATUS_SUCCESS);
    assert_eq!(
        CreateOutcome::Created(utf16(r"\x")).status(),
        STATUS_SUCCESS
    );
    assert_eq!(
        CreateOutcome::Existing(utf16(r"\x")).status(),
        STATUS_OBJECT_NAME_EXISTS
    );
}
