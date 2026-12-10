//! Renderer/environment configuration and checked texture storage arithmetic.
//!
//! Ports bounded CPU-only operations from Wine 11.22's `wined3d_main.c` and
//! `utils.c`. Adapter initialization, rendering and registry access are not
//! implemented. Texture layout calculations do not imply graphics support.
// Copyright 2002-2003 The wine-d3d team
// Copyright 2002-2003 Raphael Junqueira
// Copyright 2004 Jason Edmeades
// Copyright 2007-2008 Stefan Dösinger for CodeWeavers
// Copyright 2009 Henri Verbeet for CodeWeavers

mod texture_layout;

pub use texture_layout::{LayoutError, TextureFormat, TextureLayout, calculate_texture_layout};

pub const WINED3D_NO3D: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Renderer {
    Auto,
    Vulkan,
    OpenGl,
    No3d,
}

pub fn get_renderer(configured: Renderer) -> Renderer {
    match configured {
        Renderer::Auto => Renderer::OpenGl,
        renderer => renderer,
    }
}

pub fn creation_flags(configured: Renderer, flags: u32) -> u32 {
    if configured == Renderer::No3d {
        return flags | WINED3D_NO3D;
    }
    flags
}

/// `config_list_get_value`: first exact key, no whitespace trimming, empty values allowed.
pub fn config_list_get_value<'a>(config: &'a [u8], key: &[u8]) -> Option<&'a [u8]> {
    let c_string = |bytes: &[u8]| {
        bytes
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(bytes.len())
    };
    let config = &config[..c_string(config)];
    let key = &key[..c_string(key)];
    for field in config.split(|byte| matches!(byte, b',' | b';')) {
        if let Some(value) = field
            .strip_prefix(key)
            .and_then(|rest| rest.strip_prefix(b"="))
        {
            return Some(value);
        }
    }
    None
}

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
