//! `package.c`: the `Windows.ApplicationModel.Package` activation factory with
//! `IPackageStatics`, the `IPackage` it creates, and the `IStorageFolder`/`IStorageItem`
//! object that `get_InstalledLocation` creates.

use crate::com::{
    is_factory_iid, Guid, Hresult, Interface, E_INVALIDARG, E_NOINTERFACE, IID_IAGILEOBJECT,
    IID_IINSPECTABLE, IID_IPACKAGE, IID_IPACKAGESTATICS, IID_ISTORAGEFOLDER, IID_ISTORAGEITEM,
    IID_IUNKNOWN, S_OK,
};
use crate::path::storage_item_path;

/// The stateless `package_statics` factory, without reference-count plumbing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PackageStatics;

impl PackageStatics {
    /// `factory_QueryInterface`, which `IPackageStatics` also forwards to.
    pub fn query_interface(&self, iid: &Guid) -> Result<Interface, Hresult> {
        let iface = if is_factory_iid(iid) {
            Interface::ActivationFactory
        } else if *iid == IID_IPACKAGESTATICS {
            Interface::PackageStatics
        } else {
            return Err(E_NOINTERFACE);
        };
        Ok(iface)
    }

    not_implemented! {
        /// `factory_GetIids`, also reached through `IPackageStatics`.
        get_iids;
        /// `factory_GetRuntimeClassName`, also reached through `IPackageStatics`.
        get_runtime_class_name;
        /// `factory_GetTrustLevel`, also reached through `IPackageStatics`.
        get_trust_level;
        /// `factory_ActivateInstance`.
        activate_instance;
    }

    /// `package_statics_get_Current`: a NULL out pointer (`None`) is `E_INVALIDARG`;
    /// otherwise a new package is written.
    pub fn get_current(&self, value: Option<&mut Option<Package>>) -> Hresult {
        let Some(value) = value else {
            return E_INVALIDARG;
        };
        *value = Some(Package);
        S_OK
    }
}

/// A package returned by `get_Current`; Wine stores no package metadata.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Package;

impl Package {
    /// `package_QueryInterface`.
    pub fn query_interface(&self, iid: &Guid) -> Result<Interface, Hresult> {
        if *iid == IID_IUNKNOWN
            || *iid == IID_IINSPECTABLE
            || *iid == IID_IAGILEOBJECT
            || *iid == IID_IPACKAGE
        {
            Ok(Interface::Package)
        } else {
            Err(E_NOINTERFACE)
        }
    }

    not_implemented! {
        /// `package_GetIids`.
        get_iids;
        /// `package_GetRuntimeClassName`.
        get_runtime_class_name;
        /// `package_GetTrustLevel`.
        get_trust_level;
        /// `package_get_Id`.
        get_id;
        /// `package_get_IsFramework`.
        get_is_framework;
        /// `package_get_Dependencies`.
        get_dependencies;
    }

    /// `package_get_InstalledLocation`: a NULL out pointer (`None`) is `E_INVALIDARG`;
    /// otherwise a new storage folder is written.
    pub fn get_installed_location(&self, value: Option<&mut Option<StorageFolder>>) -> Hresult {
        let Some(value) = value else {
            return E_INVALIDARG;
        };
        *value = Some(StorageFolder);
        S_OK
    }
}

/// The stateless storage folder returned by `get_InstalledLocation`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StorageFolder;

impl StorageFolder {
    /// `storage_folder_QueryInterface`, which `IStorageItem` also forwards to. Unlike the
    /// other objects, it does not answer `IAgileObject`.
    pub fn query_interface(&self, iid: &Guid) -> Result<Interface, Hresult> {
        let iface =
            if *iid == IID_IUNKNOWN || *iid == IID_IINSPECTABLE || *iid == IID_ISTORAGEFOLDER {
                Interface::StorageFolder
            } else if *iid == IID_ISTORAGEITEM {
                Interface::StorageItem
            } else {
                return Err(E_NOINTERFACE);
            };
        Ok(iface)
    }

    not_implemented! {
        /// `storage_folder_GetIids`, also reached through `IStorageItem`.
        get_iids;
        /// `storage_folder_GetRuntimeClassName`, also reached through `IStorageItem`.
        get_runtime_class_name;
        /// `storage_folder_GetTrustLevel`, also reached through `IStorageItem`.
        get_trust_level;
        /// `storage_folder_CreateFileAsyncOverloadDefaultOptions`.
        create_file_async_overload_default_options;
        /// `storage_folder_CreateFileAsync`.
        create_file_async;
        /// `storage_folder_CreateFolderAsyncOverloadDefaultOptions`.
        create_folder_async_overload_default_options;
        /// `storage_folder_CreateFolderAsync`.
        create_folder_async;
        /// `storage_folder_GetFileAsync`.
        get_file_async;
        /// `storage_folder_GetFolderAsync`.
        get_folder_async;
        /// `storage_folder_GetItemAsync`.
        get_item_async;
        /// `storage_folder_GetFilesAsyncOverloadDefaultOptionsStartAndCount`.
        get_files_async_overload_default_options_start_and_count;
        /// `storage_folder_GetFoldersAsyncOverloadDefaultOptionsStartAndCount`.
        get_folders_async_overload_default_options_start_and_count;
        /// `storage_folder_GetItemsAsyncOverloadDefaultStartAndCount`.
        get_items_async_overload_default_start_and_count;
        /// `storage_item_RenameAsyncOverloadDefaultOptions`.
        rename_async_overload_default_options;
        /// `storage_item_RenameAsync`.
        rename_async;
        /// `storage_item_DeleteAsyncOverloadDefaultOptions`.
        delete_async_overload_default_options;
        /// `storage_item_DeleteAsync`.
        delete_async;
        /// `storage_item_GetBasicPropertiesAsync`.
        get_basic_properties_async;
        /// `storage_item_get_Name`.
        get_name;
        /// `storage_item_get_Attributes`.
        get_attributes;
        /// `storage_item_get_DateCreated`.
        get_date_created;
        /// `storage_item_IsOfType`.
        is_of_type;
    }

    /// `storage_item_get_Path`: the directory of the main module. `module_file_name` is
    /// the module's full name as the loader holds it, or the `GetLastError` code when
    /// `GetModuleFileNameW` fails. See [`storage_item_path`].
    pub fn get_path(
        &self,
        module_file_name: Result<&[u16], u32>,
        value: Option<&mut Option<Vec<u16>>>,
    ) -> Hresult {
        storage_item_path(module_file_name, value)
    }
}
