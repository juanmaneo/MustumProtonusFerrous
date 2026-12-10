//! Atom-table exhaustion, in its own test binary so the full table does not
//! affect other tests. Wine 11.22 `server/atom.c` reserves 0xc000 and
//! allocates the lowest free string atom (`add_atom_entry`).

use mpf_user32::{get_class_atom, register_class, unregister_class, ClassError};

const FIRST_STRING_ATOM: u16 = 0xc001;

#[test]
fn full_atom_table_fails_then_reuses_the_lowest_released_atom() {
    let string_atoms = usize::from(u16::MAX - FIRST_STRING_ATOM) + 1;
    let mut atoms = Vec::with_capacity(string_atoms);
    for index in 0..string_atoms {
        let expected = FIRST_STRING_ATOM
            + u16::try_from(index).expect("index should fit in the string atom range");
        let atom = register_class(&format!("ExhaustClass{index}"))
            .expect("every string atom up to 0xffff should be allocatable");
        assert_eq!(atom, expected, "atoms should be allocated lowest first");
        atoms.push(atom);
    }

    assert_eq!(
        register_class("ExhaustOverflow"),
        Err(ClassError::AtomTableFull),
        "a full atom table should reject another string class"
    );
    assert_eq!(
        get_class_atom("ExhaustOverflow"),
        Err(ClassError::DoesNotExist),
        "a failed registration should leave no class behind"
    );
    assert_eq!(
        register_class("#1234"),
        Ok(1234),
        "integer atoms do not consume string atoms"
    );
    assert_eq!(
        unregister_class("#1234"),
        Ok(()),
        "integer class should unregister"
    );

    let released = atoms[5];
    let kept = atoms[3];
    assert_eq!(
        unregister_class(released),
        Ok(()),
        "class should unregister"
    );
    assert_eq!(
        register_class("ExhaustReuse"),
        Ok(released),
        "the lowest free atom should be reused"
    );
    assert_eq!(
        get_class_atom(kept),
        Ok(kept),
        "unrelated classes should keep their atoms"
    );
}
