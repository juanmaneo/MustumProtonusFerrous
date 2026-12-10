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
//! `\??\`, and `NUL` resolution, recursive links, wineserver handle lifetime,
//! and concurrent namespace operations remain unmodelled.
//!
//! Other cases are not ported, because they need live kernel objects, handles,
//! or the OS: `test_namespace_pipe` and the `\??\PIPE\om.c-mutant` row of
//! `test_name_collisions` (`\??\` is not modelled), `test_all_kernel_objects`,
//! `test_query_object`, `test_null_device`, `test_process`, `test_token`,
//! `test_duplicate_object`, `test_object_types`, `test_get_next_*`,
//! `test_globalroot`, `test_object_identity`, `test_query_directory`,
//! `test_object_permanence`, `test_zero_access`, `test_NtAllocateReserveObject`,
//! the handle-level `test_type_mismatch`, the pointer-misalignment rows
//! (`0xdeadbeef`, `DATATYPE_MISALIGNMENT`), and the checks that a name
//! disappears after its handle closes.

use mpf_ntdll::ntstatus::{
    STATUS_ACCESS_VIOLATION, STATUS_INVALID_HANDLE, STATUS_INVALID_PARAMETER,
    STATUS_OBJECT_NAME_COLLISION, STATUS_OBJECT_NAME_EXISTS, STATUS_OBJECT_NAME_INVALID,
    STATUS_OBJECT_NAME_NOT_FOUND, STATUS_OBJECT_PATH_NOT_FOUND, STATUS_OBJECT_PATH_SYNTAX_BAD,
    STATUS_OBJECT_TYPE_MISMATCH, STATUS_SUCCESS,
};
use mpf_ntdll::om::{
    names_equal, validate_object_attributes, CreateOutcome, EntryKind, Namespace, ObjectAttributes,
    ObjectError, ObjectName, OBJECT_ATTRIBUTES_SIZE, OBJECT_NAME_LENGTH_LIMIT,
    OBJ_CASE_INSENSITIVE, OBJ_OPENIF,
};

const DIR: EntryKind = EntryKind::Directory;
const MUTANT: EntryKind = EntryKind::Object(1);
const SYMBOLIC_LINK: EntryKind = EntryKind::SymbolicLink;
const EVENT: EntryKind = EntryKind::Object(2);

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
fn test_model_symboliclink_resolution_stops_after_one_link() {
    let mut ns = base_namespace();
    make_dir(&mut ns, r"\Links");

    let first_link_path = r"\Links\first";
    let first_link_name = utf16(first_link_path);
    let first_link_attrs = ObjectAttributes::new(Some(name_of(&first_link_name)), None, 0);
    let first_link_target = utf16(r"\BaseNamedObjects");
    ns.create_symbolic_link(Some(&first_link_attrs), &first_link_target)
        .expect("creating the first link should succeed");

    let second_link_path = r"\Links\second";
    let second_link_name = utf16(second_link_path);
    let second_link_attrs = ObjectAttributes::new(Some(name_of(&second_link_name)), None, 0);
    ns.create_symbolic_link(Some(&second_link_attrs), &first_link_name)
        .expect("creating a link whose target is another link should succeed");

    let second_link_open_error = open_at(&ns, None, second_link_path, DIR, 0)
        .expect_err("the in-memory model must not recursively expand the target link");
    assert_eq!(second_link_open_error, ObjectError::TypeMismatch);
    assert_eq!(second_link_open_error.status(), STATUS_OBJECT_TYPE_MISMATCH);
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
