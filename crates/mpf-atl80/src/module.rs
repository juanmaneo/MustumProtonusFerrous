/// The module name from `MODULE = atl80.dll` in `dlls/atl80/Makefile.in`.
pub(crate) const ATL80_DLL_NAME: &str = "atl80.dll";

/// An `<assemblyIdentity>` plus the `<file>` it names, from `dlls/atl80/atl80.manifest`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssemblyIdentity {
    /// The `type` attribute.
    pub kind: &'static str,
    pub name: &'static str,
    pub version: &'static str,
    pub processor_architecture: &'static str,
    pub public_key_token: &'static str,
    pub file: &'static str,
}

/// A `<dependentAssembly>` identity, from `dlls/atl80/tests/atl80.manifest`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ManifestDependency {
    pub name: &'static str,
    pub version: &'static str,
    pub processor_architecture: &'static str,
    pub public_key_token: &'static str,
    pub language: &'static str,
}

/// The build data of `dlls/atl80/Makefile.in` and `dlls/atl80/atl80.manifest`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModuleInfo {
    /// `MODULE`.
    pub name: &'static str,
    /// `IMPORTLIB`.
    pub import_library: &'static str,
    /// `IMPORTS`.
    pub imports: [&'static str; 7],
    /// `PARENTSRC`: the directory whose sources are compiled into the DLL as well.
    pub parent_source_dir: &'static str,
    /// `SOURCES`.
    pub sources: [&'static str; 6],
    /// The side-by-side manifest embedded as resource 24 by `atl80.rc`.
    pub manifest: AssemblyIdentity,
}

/// Returns the module data of `dlls/atl80`.
pub const fn atl80_module_info() -> ModuleInfo {
    ModuleInfo {
        name: ATL80_DLL_NAME,
        import_library: "atl80",
        imports: [
            "oleaut32", "user32", "ole32", "gdi32", "advapi32", "uuid", "shlwapi",
        ],
        parent_source_dir: "../atl",
        sources: [
            "atl.c",
            "atl80.c",
            "atl80.rc",
            "atl_ax.c",
            "atl_lib.idl",
            "registrar.c",
        ],
        manifest: AssemblyIdentity {
            kind: "win32",
            name: "Microsoft.VC80.ATL",
            version: "8.0.50727.4053",
            processor_architecture: "",
            public_key_token: "1fc8b3b9a1e18e3b",
            file: ATL80_DLL_NAME,
        },
    }
}

/// The assembly that `dlls/atl80/tests/atl80.manifest` makes the test DLL depend on.
pub const fn atl80_test_manifest_dependency() -> ManifestDependency {
    ManifestDependency {
        name: "microsoft.vc80.atl",
        version: "8.0.50727.42",
        processor_architecture: "*",
        public_key_token: "1fc8b3b9a1e18e3b",
        language: "*",
    }
}
