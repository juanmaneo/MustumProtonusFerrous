//! Class identity and lifetime for the single-namespace headless registry.
//!
//! Oracle: Wine 11.22 `dlls/user32/tests/class.c`, `dlls/win32u/class.c`,
//! and `server/atom.c`.

use crate::{with_state, Atom, User32State};
use std::{error::Error, fmt, io::ErrorKind};

pub(crate) const FIRST_STRING_ATOM: Atom = 0xc001;
const MAX_NAME_UNITS: usize = 255;

/// A class name or an atom returned by registration, without pointer encoding.
///
/// Names use ASCII-insensitive matching; non-ASCII characters match exactly.
/// Decimal names `#1` through `#49151` denote integer atoms, as in Wine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ClassId<'a> {
    /// A registered name, not a NUL-terminated string.
    Name(&'a str),
    /// A class atom; zero never identifies a registered class.
    Atom(Atom),
}

impl<'a> From<&'a str> for ClassId<'a> {
    fn from(name: &'a str) -> Self {
        Self::Name(name)
    }
}

impl From<Atom> for ClassId<'_> {
    fn from(atom: Atom) -> Self {
        Self::Atom(atom)
    }
}

/// An owned snapshot of the class metadata modeled by this crate.
///
/// This is not `WNDCLASSEX`: module instances, window procedures, class styles,
/// extra bytes, menus, icons, cursors, and brushes are not represented.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassInfo {
    /// The registered class atom, valid until the class is unregistered.
    pub atom: Atom,
    /// The original registered spelling, or `#decimal` for an integer atom.
    pub name: String,
}

/// A class registration, lookup, creation, or lifetime failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ClassError {
    /// Registration received an empty name or an embedded NUL.
    InvalidName,
    /// Registration received more than 255 UTF-16 code units.
    NameTooLong,
    /// A class with the same name or integer atom is already registered.
    AlreadyExists,
    /// The name or atom does not identify a registered class.
    DoesNotExist,
    /// At least one live window still belongs to the class.
    HasWindows,
    /// All available string class atoms are in use.
    AtomTableFull,
}

impl ClassError {
    /// Returns a portable classification of this failure.
    #[must_use]
    pub const fn kind(&self) -> ErrorKind {
        match self {
            Self::InvalidName | Self::NameTooLong => ErrorKind::InvalidInput,
            Self::AlreadyExists => ErrorKind::AlreadyExists,
            Self::DoesNotExist => ErrorKind::NotFound,
            Self::HasWindows => ErrorKind::ResourceBusy,
            Self::AtomTableFull => ErrorKind::OutOfMemory,
        }
    }

    /// Returns the corresponding Win32 error number, without setting last error.
    #[must_use]
    pub const fn raw_os_error(&self) -> i32 {
        match self {
            Self::InvalidName => 123,    // ERROR_INVALID_NAME
            Self::NameTooLong => 87,     // ERROR_INVALID_PARAMETER
            Self::AlreadyExists => 1410, // ERROR_CLASS_ALREADY_EXISTS
            Self::DoesNotExist => 1411,  // ERROR_CLASS_DOES_NOT_EXIST
            Self::HasWindows => 1412,    // ERROR_CLASS_HAS_WINDOWS
            Self::AtomTableFull => 8,    // ERROR_NOT_ENOUGH_MEMORY
        }
    }
}

impl fmt::Display for ClassError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidName => "class name is empty or contains a NUL",
            Self::NameTooLong => "class name exceeds 255 UTF-16 code units",
            Self::AlreadyExists => "class is already registered",
            Self::DoesNotExist => "class is not registered",
            Self::HasWindows => "class still has live windows",
            Self::AtomTableFull => "class atom table is full",
        })
    }
}

impl Error for ClassError {}

fn validate_name(name: &str) -> Result<(), ClassError> {
    if name.is_empty() || name.contains('\0') {
        return Err(ClassError::InvalidName);
    }
    if name.encode_utf16().count() > MAX_NAME_UNITS {
        return Err(ClassError::NameTooLong);
    }
    Ok(())
}

/// Lowest unused string atom, as in Wine's `add_atom_entry`.
fn lowest_free_string_atom(state: &User32State) -> Result<Atom, ClassError> {
    let mut candidate = FIRST_STRING_ATOM;
    for used in state
        .classes
        .range(FIRST_STRING_ATOM..)
        .map(|(atom, _)| *atom)
    {
        if used != candidate {
            break;
        }
        candidate = candidate.checked_add(1).ok_or(ClassError::AtomTableFull)?;
    }
    Ok(candidate)
}

fn integer_atom(name: &str) -> Option<Atom> {
    let digits = name.strip_prefix('#')?;
    if digits.is_empty() {
        return None;
    }
    let mut value: Atom = 0;
    for digit in digits.bytes() {
        if !digit.is_ascii_digit() {
            return None;
        }
        value = value
            .checked_mul(10)?
            .checked_add(Atom::from(digit - b'0'))?;
        if value >= 0xc000 {
            return None;
        }
    }
    (value != 0).then_some(value)
}

pub(crate) fn resolve_class<'state>(
    state: &'state User32State,
    class: ClassId<'_>,
) -> Result<&'state ClassInfo, ClassError> {
    let atom = match class {
        ClassId::Atom(value) => value,
        ClassId::Name(name) => {
            // GetClassInfoEx and UnregisterClass report a missing class even
            // when the name cannot be registered, rather than changing state.
            validate_name(name).map_err(|_invalid_name| ClassError::DoesNotExist)?;
            match integer_atom(name) {
                Some(value) => value,
                None => *state
                    .atoms
                    .get(&name.to_ascii_uppercase())
                    .ok_or(ClassError::DoesNotExist)?,
            }
        }
    };
    state.classes.get(&atom).ok_or(ClassError::DoesNotExist)
}

/// Registers a name in the existing single headless class namespace.
///
/// Matching is ASCII-insensitive (not Wine's complete Unicode case mapping).
/// Names contain at most 255 UTF-16 code units and no NUL. Integer names such
/// as `#1234` return that atom; other names receive the lowest free atom in
/// `0xc001..=0xffff`. Registration does not create a GUI class or install a
/// window procedure.
///
/// # Errors
/// Returns [`ClassError::InvalidName`], [`ClassError::NameTooLong`],
/// [`ClassError::AlreadyExists`], or [`ClassError::AtomTableFull`]. Failure
/// leaves the registry, existing windows, and atom allocation unchanged.
#[must_use = "class registration can fail"]
pub fn register_class(name: &str) -> Result<Atom, ClassError> {
    validate_name(name)?;
    let key = name.to_ascii_uppercase();
    let integral = integer_atom(name);
    with_state(|state| {
        if state.atoms.contains_key(&key)
            || integral.is_some_and(|value| state.classes.contains_key(&value))
        {
            return Err(ClassError::AlreadyExists);
        }
        let atom = match integral {
            Some(value) => value,
            None => lowest_free_string_atom(state)?,
        };
        let registered_name = match integral {
            Some(value) => format!("#{value}"),
            None => name.to_owned(),
        };
        state.classes.insert(
            atom,
            ClassInfo {
                atom,
                name: registered_name,
            },
        );
        if integral.is_none() {
            state.atoms.insert(key, atom);
        }
        Ok(atom)
    })
}

/// Looks up the modeled metadata by registered name or atom.
///
/// The returned snapshot owns its name and remains readable after unregister;
/// it does not keep the registration alive. No window or registration is made.
///
/// # Errors
/// Returns [`ClassError::DoesNotExist`] for an unknown atom (including zero),
/// an unknown name, or a name that cannot be registered. State is unchanged.
#[must_use = "class lookup can fail"]
pub fn get_class_info<'a>(class: impl Into<ClassId<'a>>) -> Result<ClassInfo, ClassError> {
    let identity = class.into();
    with_state(|state| resolve_class(state, identity).cloned())
}

/// Looks up a registered class atom by name or atom, without registering it.
///
/// # Errors
/// Returns [`ClassError::DoesNotExist`] under the same conditions as
/// [`get_class_info`], without changing any state.
#[must_use = "class atom lookup can fail"]
pub fn get_class_atom<'a>(class: impl Into<ClassId<'a>>) -> Result<Atom, ClassError> {
    let identity = class.into();
    with_state(|state| resolve_class(state, identity).map(|info| info.atom))
}

/// Unregisters a class by name or atom only after all its windows are destroyed.
///
/// Lookup, live-window validation, and removal use the same lock as window
/// creation/destruction. Destruction alone never unregisters a class. Released
/// string atoms can be reused, so an atom is not a permanent identity token.
///
/// # Errors
/// Returns [`ClassError::DoesNotExist`] for an unknown/invalid name or atom,
/// or [`ClassError::HasWindows`] while a live window uses the class. Either
/// failure leaves class metadata, atoms, and all windows unchanged.
#[must_use = "unregister can fail while windows are alive"]
pub fn unregister_class<'a>(class: impl Into<ClassId<'a>>) -> Result<(), ClassError> {
    let identity = class.into();
    with_state(|state| {
        let info = resolve_class(state, identity)?;
        if state
            .windows
            .values()
            .any(|window| window.class_atom == Some(info.atom))
        {
            return Err(ClassError::HasWindows);
        }
        let atom = info.atom;
        let key = info.name.to_ascii_uppercase();
        state.classes.remove(&atom);
        state.atoms.remove(&key);
        Ok(())
    })
}
