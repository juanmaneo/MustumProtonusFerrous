//! Pending credentials queue and `CredUIConfirmCredentialsW` from Wine's
//! `dlls/credui/credui_main.c`.

use crate::{until_nul, ERROR_INVALID_PARAMETER, ERROR_SUCCESS};

/// The target name was not present in the pending credentials store.
pub const ERROR_NOT_FOUND: u32 = 1168;
/// Generic credential (`CRED_TYPE_GENERIC`), used when `CREDUI_FLAGS_GENERIC_CREDENTIALS` was set.
pub const CRED_TYPE_GENERIC: u32 = 1;
/// Domain password credential (`CRED_TYPE_DOMAIN_PASSWORD`).
pub const CRED_TYPE_DOMAIN_PASSWORD: u32 = 2;
/// Enterprise persistence scope (`CRED_PERSIST_ENTERPRISE`), used by Wine's `save_credentials`.
pub const CRED_PERSIST_ENTERPRISE: u32 = 3;

/// Credential payload passed to the vault writer (`CredWriteW`) when a pending
/// credential is confirmed, mirroring Wine's `save_credentials`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedCredential {
    /// Either [`CRED_TYPE_GENERIC`] or [`CRED_TYPE_DOMAIN_PASSWORD`].
    pub cred_type: u32,
    /// Persistence scope; Wine always sets [`CRED_PERSIST_ENTERPRISE`].
    pub persist: u32,
    /// Target name UTF-16 code units without a trailing NUL.
    pub target_name: Vec<u16>,
    /// User name UTF-16 code units without a trailing NUL.
    pub user_name: Vec<u16>,
    /// Password encoded as little-endian UTF-16 bytes without a trailing NUL
    /// (`lstrlenW(pszPassword) * sizeof(WCHAR)`).
    pub credential_blob: Vec<u8>,
}

#[derive(Debug)]
struct PendingEntry {
    target_name: Vec<u16>,
    username: Vec<u16>,
    password: Vec<u16>,
    generic: bool,
}

impl Drop for PendingEntry {
    fn drop(&mut self) {
        // Mirror Wine's `SecureZeroMemory` on pending password buffers when an
        // entry is overwritten, confirmed, discarded, or cleaned up on detach.
        self.password.fill(0);
    }
}

/// Explicit store for pending credentials awaiting confirmation, replacing
/// Wine's process-global `pending_credentials_list`.
#[derive(Debug, Default)]
pub struct PendingCredentials {
    entries: Vec<PendingEntry>,
}

impl PendingCredentials {
    /// Creates an empty pending credentials store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of currently staged pending credentials.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when no pending credentials are staged.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Stages a credential awaiting confirmation, as `CredUIPromptForCredentialsW`
    /// does when `CREDUI_FLAGS_EXPECT_CONFIRMATION` is set and saving is enabled.
    ///
    /// Each UTF-16 slice is read up to its first NUL (or its full length when no
    /// NUL is present). If an entry for the exact same `target_name` (case-sensitive
    /// UTF-16 equality, matching `lstrcmpW`) already exists, its user name,
    /// password, and `generic` flag are overwritten in place.
    pub fn stage(
        &mut self,
        target_name: &[u16],
        username: &[u16],
        password: &[u16],
        generic: bool,
    ) {
        let target = until_nul(target_name);
        let user = until_nul(username);
        let pass = until_nul(password);

        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|entry| entry.target_name.as_slice() == target)
        {
            existing.username.clear();
            existing.username.extend_from_slice(user);
            // Zero the previous password before replacing it, matching Wine's
            // `SecureZeroMemory` in `CredUIPromptForCredentialsW`.
            existing.password.fill(0);
            existing.password.clear();
            existing.password.extend_from_slice(pass);
            existing.generic = generic;
            return;
        }

        self.entries.push(PendingEntry {
            target_name: target.to_vec(),
            username: user.to_vec(),
            password: pass.to_vec(),
            generic,
        });
    }

    /// Confirms or discards the pending credential for `target_name`, as Wine's
    /// `CredUIConfirmCredentialsW` does.
    ///
    /// - Returns [`ERROR_INVALID_PARAMETER`] when `target_name` is `None`.
    /// - Returns [`ERROR_NOT_FOUND`] when no staged entry matches `target_name`.
    /// - When a matching entry exists, removes it from the store. If `confirm`
    ///   is `true`, constructs a [`SavedCredential`] and invokes `save`,
    ///   returning its Win32 error code. If `confirm` is `false`, returns
    ///   [`ERROR_SUCCESS`] without calling `save`.
    pub fn confirm_credentials_w<F>(
        &mut self,
        target_name: Option<&[u16]>,
        confirm: bool,
        save: F,
    ) -> u32
    where
        F: FnOnce(&SavedCredential) -> u32,
    {
        let Some(target_units) = target_name else {
            return ERROR_INVALID_PARAMETER;
        };
        let target = until_nul(target_units);
        let Some(index) = self
            .entries
            .iter()
            .position(|entry| entry.target_name.as_slice() == target)
        else {
            return ERROR_NOT_FOUND;
        };

        let entry = self.entries.remove(index);
        if !confirm {
            return ERROR_SUCCESS;
        }

        let credential = SavedCredential {
            cred_type: if entry.generic {
                CRED_TYPE_GENERIC
            } else {
                CRED_TYPE_DOMAIN_PASSWORD
            },
            persist: CRED_PERSIST_ENTERPRISE,
            target_name: entry.target_name.clone(),
            user_name: entry.username.clone(),
            credential_blob: entry
                .password
                .iter()
                .flat_map(|unit| unit.to_le_bytes())
                .collect(),
        };
        save(&credential)
    }

    /// Removes and zeroes all staged pending credentials, matching Wine's
    /// `DllMain(DLL_PROCESS_DETACH)` cleanup.
    pub fn clear(&mut self) {
        self.entries.clear();
    }
}
