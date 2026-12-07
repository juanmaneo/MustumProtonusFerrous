//! Safe behavioral model of Wine's `prntvpt.dll` print-ticket provider.
//!
//! The crate models the DLL's documented export surface and Wine's ticket conversion,
//! merge, verification, and capability-generation behavior without implementing Win32
//! ABI pointers, COM streams, native spooler handles, or GDI calls. Printer interaction
//! is supplied as a safe [`PrinterBackend`] implementation.

#![forbid(unsafe_code)]

mod capabilities;
mod caps;
mod conversions;
mod error;
mod exports;
mod media;
mod namespaces;
mod options;
mod provider;
mod ticket;

pub use capabilities::pt_get_print_capabilities;
pub use caps::{
    DeviceMetrics, ImageableArea, PaperOption, imageable_area, mul_div, paper_size_options,
    pixels_to_mm_x1000,
};
pub use conversions::{
    MergeResult, convert_devmode_to_print_ticket_thunk2, convert_print_ticket_to_devmode_thunk2,
    devmode_to_ticket, get_print_capabilities_thunk2, pt_convert_devmode_to_print_ticket,
    pt_convert_print_ticket_to_devmode, pt_merge_and_validate_print_ticket, ticket_to_devmode,
};
pub use error::{
    BackendError, E_FAIL, E_HANDLE, E_INVALIDARG, E_NOTIMPL, E_OUTOFMEMORY, E_PRINTTICKET_FORMAT,
    HResult, PrntvptError, S_OK, S_PT_CONFLICT_RESOLVED, S_PT_NO_CONFLICT, hresult_from_win32,
};
pub use exports::{
    EXCEPTION_NONCONTINUABLE, EXCEPTION_WINE_STUB, EXPORTS, Export, ExportKind, StubException,
    export, export_kind, resolve_export, wine_stub_exception,
};
pub use media::{media_to_paper, paper_to_media};
pub use namespaces::selection_namespaces;
pub use options::{
    document_collate_from_option, document_collate_option, is_valid_node_name,
    page_orientation_from_option, page_orientation_option, page_output_color_from_option,
    page_output_color_option, page_scaling_from_option, page_scaling_option,
};
pub use provider::{
    PaperCapabilities, PrintProvider, PrinterBackend, PrinterCapabilities, PrinterProfile,
    bind_pt_provider_thunk, pt_close_provider, pt_open_provider, pt_open_provider_ex,
    pt_query_schema_version_support, pt_release_memory, unbind_pt_provider_thunk,
};
pub use ticket::verify_print_ticket;

/// `DMPAPER_LETTER`.
pub const DMPAPER_LETTER: i32 = 1;
/// `DMPAPER_LEGAL`.
pub const DMPAPER_LEGAL: i32 = 5;
/// `DMPAPER_EXECUTIVE`.
pub const DMPAPER_EXECUTIVE: i32 = 7;
/// `DMPAPER_A3`.
pub const DMPAPER_A3: i32 = 8;
/// `DMPAPER_A4`.
pub const DMPAPER_A4: i32 = 9;
/// `DMPAPER_A5`.
pub const DMPAPER_A5: i32 = 11;
/// `DMPAPER_B4`.
pub const DMPAPER_B4: i32 = 12;
/// `DMPAPER_B5`.
pub const DMPAPER_B5: i32 = 13;

/// `DMORIENT_PORTRAIT`.
pub const DMORIENT_PORTRAIT: i32 = 1;
/// `DMORIENT_LANDSCAPE`.
pub const DMORIENT_LANDSCAPE: i32 = 2;

/// `DMCOLOR_MONOCHROME`.
pub const DMCOLOR_MONOCHROME: i32 = 1;
/// `DMCOLOR_COLOR`.
pub const DMCOLOR_COLOR: i32 = 2;

/// `DMCOLLATE_FALSE`.
pub const DMCOLLATE_FALSE: i32 = 0;
/// `DMCOLLATE_TRUE`.
pub const DMCOLLATE_TRUE: i32 = 1;

/// `DMBIN_AUTO`.
pub const DMBIN_AUTO: i32 = 7;

/// `DM_ORIENTATION`.
pub const DM_ORIENTATION: u32 = 0x0000_0001;
/// `DM_PAPERSIZE`.
pub const DM_PAPERSIZE: u32 = 0x0000_0002;
/// `DM_PAPERLENGTH`.
pub const DM_PAPERLENGTH: u32 = 0x0000_0004;
/// `DM_PAPERWIDTH`.
pub const DM_PAPERWIDTH: u32 = 0x0000_0008;
/// `DM_SCALE`.
pub const DM_SCALE: u32 = 0x0000_0010;
/// `DM_COPIES`.
pub const DM_COPIES: u32 = 0x0000_0100;
/// `DM_DEFAULTSOURCE`.
pub const DM_DEFAULTSOURCE: u32 = 0x0000_0200;
/// `DM_PRINTQUALITY`.
pub const DM_PRINTQUALITY: u32 = 0x0000_0400;
/// `DM_COLOR`.
pub const DM_COLOR: u32 = 0x0000_0800;
/// `DM_YRESOLUTION`.
pub const DM_YRESOLUTION: u32 = 0x0000_2000;
/// `DM_COLLATE`.
pub const DM_COLLATE: u32 = 0x0000_8000;
/// `DM_LOGPIXELS`.
pub const DM_LOGPIXELS: u32 = 0x0002_0000;

/// The minimum `DEVMODEW` byte length through the end of `dmFields`.
pub const DEVMODE_FIELDS_SIZE: u16 = 76;
/// The full modeled `DEVMODEW` byte length produced by ticket conversion.
pub const DEVMODEW_SIZE: u16 = 220;

/// Scope constants used by PrintTicket entry points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(i32)]
pub enum PrintTicketScope {
    /// Only page-scope fields are read or written.
    Page = 0,
    /// Page and document-scope fields are read or written.
    Document = 1,
    /// Page, document, and job-scope fields are read or written.
    Job = 2,
}

/// `EDefaultDevmodeType` values; Wine currently ignores this argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum DefaultDevmodeType {
    /// Use the user default DEVMODE.
    User = 0,
    /// Use the printer default DEVMODE.
    Printer = 1,
}

/// `struct size` from Wine's `ticket.c`, in micrometres for media sizes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Size {
    /// Width in micrometres.
    pub width: i32,
    /// Height in micrometres.
    pub height: i32,
}

/// `struct media` from Wine's `ticket.c`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Media {
    /// Windows paper code.
    pub paper: i32,
    /// Physical media size.
    pub size: Size,
}

/// `struct resolution` from Wine's `ticket.c`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Resolution {
    /// Horizontal resolution in DPI.
    pub x: i32,
    /// Vertical resolution in DPI.
    pub y: i32,
}

/// `struct page` from Wine's `ticket.c`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Page {
    /// Media and media size.
    pub media: Media,
    /// Horizontal and vertical resolution.
    pub resolution: Resolution,
    /// Windows orientation value.
    pub orientation: i32,
    /// Page scaling percentage.
    pub scaling: i32,
    /// Windows color mode.
    pub color: i32,
}

/// `struct document` from Wine's `ticket.c`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Document {
    /// Windows collate value.
    pub collate: i32,
}

/// `struct job` from Wine's `ticket.c`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Job {
    /// Number of copies.
    pub copies: i32,
    /// Windows input-bin value.
    pub input_bin: i32,
}

/// `struct ticket` from Wine's `ticket.c`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ticket {
    /// Job-scope settings.
    pub job: Job,
    /// Document-scope settings.
    pub document: Document,
    /// Page-scope settings.
    pub page: Page,
}

/// The `DEVMODEW` fields read and written by Wine's ticket conversion routines.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Devmode {
    /// `dmSize` in bytes.
    pub dm_size: u16,
    /// `dmDriverExtra` in bytes.
    pub dm_driver_extra: u16,
    /// `dmFields` bit mask.
    pub fields: u32,
    /// `dmOrientation`.
    pub orientation: i16,
    /// `dmPaperSize`.
    pub paper_size: i16,
    /// `dmPaperLength`.
    pub paper_length: i16,
    /// `dmPaperWidth`.
    pub paper_width: i16,
    /// `dmScale`.
    pub scale: i16,
    /// `dmCopies`.
    pub copies: i16,
    /// `dmDefaultSource`.
    pub default_source: i16,
    /// `dmPrintQuality`.
    pub print_quality: i16,
    /// `dmColor`.
    pub color: i16,
    /// `dmYResolution`.
    pub y_resolution: i16,
    /// `dmCollate`.
    pub collate: i16,
    /// `dmLogPixels`.
    pub log_pixels: u16,
}

impl Devmode {
    /// Checks the size fields and all flagged fields using Wine's `IsValidDevmodeW` rules.
    ///
    /// # Errors
    /// Returns [`PrntvptError::InvalidDevmode`] when the supplied buffer or structure is too small.
    pub fn validate_buffer_size(&self, buffer_size: usize) -> Result<(), PrntvptError> {
        conversions::validate_devmode(self, buffer_size)
    }
}
