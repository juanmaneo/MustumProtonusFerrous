//! Portable resource-flag validation behavior from Wine's `dlls/d3d11`.

pub const MODULE: &str = "d3d11.dll";
pub const IMPORTS: &str = "dxguid uuid dxgi wined3d";
pub const EXPORT_DECLARATIONS: usize = 45;
pub const STUB_DECLARATIONS: usize = 33;
pub const BUILD_INPUTS: usize = 11;

pub const RESOURCE_DIMENSION_BUFFER: u32 = 1;

pub const USAGE_DEFAULT: u32 = 0;
pub const USAGE_IMMUTABLE: u32 = 1;
pub const USAGE_DYNAMIC: u32 = 2;
pub const USAGE_STAGING: u32 = 3;

pub const BIND_VERTEX_BUFFER: u32 = 0x1;
pub const BIND_INDEX_BUFFER: u32 = 0x2;
pub const BIND_CONSTANT_BUFFER: u32 = 0x4;
pub const BIND_SHADER_RESOURCE: u32 = 0x8;
pub const BIND_STREAM_OUTPUT: u32 = 0x10;
pub const BIND_RENDER_TARGET: u32 = 0x20;
pub const BIND_DEPTH_STENCIL: u32 = 0x40;
pub const BIND_UNORDERED_ACCESS: u32 = 0x80;

pub const CPU_ACCESS_WRITE: u32 = 0x1_0000;
pub const CPU_ACCESS_READ: u32 = 0x2_0000;

pub const RESOURCE_MISC_SHARED: u32 = 0x2;
pub const RESOURCE_MISC_SHARED_KEYEDMUTEX: u32 = 0x100;
pub const RESOURCE_MISC_SHARED_NTHANDLE: u32 = 0x800;

pub const FEATURE_LEVEL_10_0: u32 = 0xa000;
pub const FEATURE_LEVEL_11_0: u32 = 0xb000;

/// Validates the usage, bind, CPU-access, and sharing flags for a D3D11 resource.
///
/// Values use the corresponding D3D11 constants. As in Wine, every resource
/// dimension other than `RESOURCE_DIMENSION_BUFFER` is treated as a texture.
pub fn validate_resource_flags(
    resource_dimension: u32,
    usage: u32,
    bind_flags: u32,
    cpu_access_flags: u32,
    misc_flags: u32,
    feature_level: u32,
) -> bool {
    let is_texture = resource_dimension != RESOURCE_DIMENSION_BUFFER;
    let shared_flags = RESOURCE_MISC_SHARED | RESOURCE_MISC_SHARED_KEYEDMUTEX;

    if misc_flags & RESOURCE_MISC_SHARED != 0 && misc_flags & RESOURCE_MISC_SHARED_KEYEDMUTEX != 0 {
        return false;
    }

    if misc_flags & RESOURCE_MISC_SHARED_NTHANDLE != 0 && misc_flags & shared_flags == 0 {
        return false;
    }

    if misc_flags & shared_flags != 0 {
        if usage == USAGE_DYNAMIC || usage == USAGE_IMMUTABLE {
            return false;
        }
        if feature_level < FEATURE_LEVEL_10_0 {
            return false;
        }
    }

    if misc_flags & RESOURCE_MISC_SHARED_NTHANDLE != 0 && usage == USAGE_STAGING {
        return false;
    }

    match usage {
        USAGE_DEFAULT => {
            if (bind_flags == BIND_SHADER_RESOURCE && feature_level >= FEATURE_LEVEL_11_0)
                || (is_texture && bind_flags == BIND_RENDER_TARGET)
                || bind_flags == BIND_UNORDERED_ACCESS
            {
                return true;
            }
            cpu_access_flags == 0
        }
        USAGE_IMMUTABLE => {
            bind_flags != 0 && bind_flags_are_gpu_read_only(bind_flags) && cpu_access_flags == 0
        }
        USAGE_DYNAMIC => {
            bind_flags != 0
                && bind_flags_are_gpu_read_only(bind_flags)
                && cpu_access_flags == CPU_ACCESS_WRITE
        }
        USAGE_STAGING => bind_flags == 0 && cpu_access_flags != 0,
        _ => false,
    }
}

fn bind_flags_are_gpu_read_only(bind_flags: u32) -> bool {
    let read_only_flags =
        BIND_VERTEX_BUFFER | BIND_INDEX_BUFFER | BIND_CONSTANT_BUFFER | BIND_SHADER_RESOURCE;
    bind_flags & !read_only_flags == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUFFER: u32 = RESOURCE_DIMENSION_BUFFER;
    const TEXTURE2D: u32 = 3;
    const FL_9_3: u32 = 0x9300;
    const FL_10_0: u32 = FEATURE_LEVEL_10_0;
    const FL_11_0: u32 = FEATURE_LEVEL_11_0;

    fn validate(
        dimension: u32,
        usage: u32,
        bind: u32,
        cpu_access: u32,
        misc: u32,
        feature_level: u32,
    ) -> bool {
        validate_resource_flags(dimension, usage, bind, cpu_access, misc, feature_level)
    }

    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "d3d11.dll");
        assert_eq!(IMPORTS, "dxguid uuid dxgi wined3d");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (45, 33, 11)
        );
    }

    #[test]
    fn default_resources_reject_cpu_access_except_documented_bind_cases() {
        assert!(validate(
            BUFFER,
            USAGE_DEFAULT,
            BIND_VERTEX_BUFFER,
            0,
            0,
            FL_11_0
        ));
        assert!(!validate(
            BUFFER,
            USAGE_DEFAULT,
            BIND_VERTEX_BUFFER,
            CPU_ACCESS_WRITE,
            0,
            FL_11_0
        ));
        assert!(!validate(
            BUFFER,
            USAGE_DEFAULT,
            BIND_SHADER_RESOURCE,
            CPU_ACCESS_READ,
            0,
            FL_9_3
        ));
        assert!(validate(
            BUFFER,
            USAGE_DEFAULT,
            BIND_SHADER_RESOURCE,
            CPU_ACCESS_READ,
            0,
            FL_11_0
        ));
        assert!(validate(
            TEXTURE2D,
            USAGE_DEFAULT,
            BIND_RENDER_TARGET,
            CPU_ACCESS_WRITE,
            0,
            FL_9_3
        ));
        assert!(validate(
            BUFFER,
            USAGE_DEFAULT,
            BIND_UNORDERED_ACCESS,
            CPU_ACCESS_READ,
            0,
            FL_9_3
        ));
    }

    #[test]
    fn immutable_and_dynamic_usage_require_gpu_read_only_bindings() {
        let read_only = BIND_VERTEX_BUFFER | BIND_SHADER_RESOURCE;
        assert!(validate(
            BUFFER,
            USAGE_IMMUTABLE,
            BIND_VERTEX_BUFFER,
            0,
            0,
            FL_11_0
        ));
        assert!(validate(BUFFER, USAGE_IMMUTABLE, read_only, 0, 0, FL_11_0));
        assert!(!validate(BUFFER, USAGE_IMMUTABLE, 0, 0, 0, FL_11_0));
        assert!(!validate(
            BUFFER,
            USAGE_IMMUTABLE,
            BIND_STREAM_OUTPUT,
            0,
            0,
            FL_11_0
        ));
        assert!(!validate(
            BUFFER,
            USAGE_IMMUTABLE,
            BIND_VERTEX_BUFFER,
            CPU_ACCESS_READ,
            0,
            FL_11_0
        ));

        assert!(validate(
            BUFFER,
            USAGE_DYNAMIC,
            BIND_VERTEX_BUFFER,
            CPU_ACCESS_WRITE,
            0,
            FL_11_0
        ));
        assert!(!validate(
            BUFFER,
            USAGE_DYNAMIC,
            BIND_VERTEX_BUFFER,
            CPU_ACCESS_READ,
            0,
            FL_11_0
        ));
        assert!(!validate(
            BUFFER,
            USAGE_DYNAMIC,
            BIND_VERTEX_BUFFER,
            CPU_ACCESS_WRITE | CPU_ACCESS_READ,
            0,
            FL_11_0
        ));
        assert!(!validate(
            BUFFER,
            USAGE_DYNAMIC,
            BIND_RENDER_TARGET,
            CPU_ACCESS_WRITE,
            0,
            FL_11_0
        ));
    }

    #[test]
    fn staging_resources_require_cpu_access_and_no_bind_flags() {
        assert!(validate(
            BUFFER,
            USAGE_STAGING,
            0,
            CPU_ACCESS_READ | CPU_ACCESS_WRITE,
            0,
            FL_11_0
        ));
        assert!(!validate(BUFFER, USAGE_STAGING, 0, 0, 0, FL_11_0));
        assert!(!validate(
            BUFFER,
            USAGE_STAGING,
            BIND_VERTEX_BUFFER,
            CPU_ACCESS_READ,
            0,
            FL_11_0
        ));
        assert!(!validate(BUFFER, 99, 0, 0, 0, FL_11_0));
    }

    #[test]
    fn shared_resource_flags_enforce_exclusive_and_usage_rules() {
        assert!(!validate(
            BUFFER,
            USAGE_DEFAULT,
            BIND_VERTEX_BUFFER,
            0,
            RESOURCE_MISC_SHARED | RESOURCE_MISC_SHARED_KEYEDMUTEX,
            FL_11_0
        ));
        assert!(!validate(
            BUFFER,
            USAGE_DEFAULT,
            BIND_VERTEX_BUFFER,
            0,
            RESOURCE_MISC_SHARED_NTHANDLE,
            FL_11_0
        ));
        assert!(!validate(
            BUFFER,
            USAGE_DYNAMIC,
            BIND_VERTEX_BUFFER,
            CPU_ACCESS_WRITE,
            RESOURCE_MISC_SHARED,
            FL_11_0
        ));
        assert!(!validate(
            BUFFER,
            USAGE_DEFAULT,
            BIND_VERTEX_BUFFER,
            0,
            RESOURCE_MISC_SHARED,
            FL_9_3
        ));
        assert!(validate(
            BUFFER,
            USAGE_DEFAULT,
            BIND_VERTEX_BUFFER,
            0,
            RESOURCE_MISC_SHARED,
            FL_10_0
        ));
        assert!(!validate(
            BUFFER,
            USAGE_STAGING,
            0,
            CPU_ACCESS_READ,
            RESOURCE_MISC_SHARED_NTHANDLE | RESOURCE_MISC_SHARED,
            FL_11_0
        ));
    }
}
