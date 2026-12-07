use std::thread::{self, ThreadId};

use crate::{BackendError, DeviceMetrics, Devmode, PrntvptError};

/// Data returned by the three parallel `DC_PAPERSIZE`, `DC_PAPERS` and `DC_PAPERNAMES` calls.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PaperCapabilities {
    /// `DC_PAPERS` paper codes, in device order.
    pub paper_codes: Vec<u16>,
    /// `DC_PAPERSIZE` values in tenths of a millimetre, in device order.
    pub sizes_tenths_mm: Vec<(i32, i32)>,
    /// `DC_PAPERNAMES` display strings, in device order.
    pub display_names: Vec<String>,
}

/// The subset of `DeviceCapabilitiesW` and device-context metrics consumed by Wine.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrinterCapabilities {
    /// Paper list data used by the media-size capability writer.
    pub papers: PaperCapabilities,
    /// Device metrics used by the imageable-size capability writer; `None` models `CreateDCW` failure.
    pub device_metrics: Option<DeviceMetrics>,
    /// `DC_COLORDEVICE` result; Wine reads it but emits an empty feature regardless.
    pub color_device: i32,
    /// `DC_ENUMRESOLUTIONS` values; Wine requires a positive count but emits no options.
    pub resolutions: Vec<(i32, i32)>,
    /// `DC_ORIENTATION` result; Wine reads it but emits an empty feature regardless.
    pub landscape_orientation: i32,
    /// `DC_COLLATE` result; Wine reads it but emits an empty feature regardless.
    pub collate: i32,
    /// `DC_BINS` values; Wine requires a positive count but emits no options.
    pub bins: Vec<u16>,
    /// `DC_COPIES` result; Wine reads it but emits an empty parameter definition.
    pub max_copies: i32,
    /// Win32 error code used if a requested capability or the printer DC is unavailable.
    pub unavailable_error: u32,
}

/// One printer's default DEVMODE projection and queried capabilities.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrinterProfile {
    /// The printer's default DEVMODE fields used to initialize every ticket operation.
    pub default_devmode: Devmode,
    /// Device capability data used to construct PrintCapabilities XML.
    pub capabilities: PrinterCapabilities,
}

/// Abstracts `OpenPrinterW`, `GetPrinterW` and the device calls behind a safe interface.
pub trait PrinterBackend {
    /// Opens a named printer and returns its default mode and capability snapshot.
    fn open_printer(&self, printer: &str) -> Result<PrinterProfile, BackendError>;
}

/// A safe, thread-affine model of Wine's `prn_provider` handle.
///
/// The model owns a capability snapshot instead of a Win32 printer handle. It preserves the
/// provider's owner-thread and closed-handle checks but does not perform native spooler or GDI I/O.
pub struct PrintProvider {
    printer_name: String,
    profile: PrinterProfile,
    owner: ThreadId,
    closed: bool,
}

impl PrintProvider {
    fn open<B: PrinterBackend + ?Sized>(backend: &B, printer: &str) -> Result<Self, PrntvptError> {
        let profile = backend
            .open_printer(printer)
            .map_err(PrntvptError::PrinterOpen)?;
        Ok(Self {
            printer_name: printer.to_owned(),
            profile,
            owner: thread::current().id(),
            closed: false,
        })
    }

    /// Returns the exact printer name supplied to `PTOpenProvider*`.
    pub fn printer_name(&self) -> &str {
        &self.printer_name
    }

    /// Closes this provider. A closed provider or a call from a different thread is `E_HANDLE`.
    ///
    /// # Errors
    /// Returns [`PrntvptError::InvalidHandle`] when the handle is closed or belongs to another thread.
    pub fn close(&mut self) -> Result<(), PrntvptError> {
        self.ensure_open()?;
        self.closed = true;
        Ok(())
    }

    pub(crate) fn ensure_open(&self) -> Result<(), PrntvptError> {
        if self.closed || self.owner != thread::current().id() {
            Err(PrntvptError::InvalidHandle)
        } else {
            Ok(())
        }
    }

    pub(crate) fn default_devmode(&self) -> &Devmode {
        &self.profile.default_devmode
    }

    pub(crate) fn capabilities(&self) -> &PrinterCapabilities {
        &self.profile.capabilities
    }
}

/// Implements `PTOpenProvider`: only version 1 is accepted by Wine.
///
/// # Errors
/// Returns [`PrntvptError::InvalidArgument`] for versions other than 1, or the backend's open error.
pub fn pt_open_provider<B: PrinterBackend + ?Sized>(
    backend: &B,
    printer: &str,
    version: u32,
) -> Result<PrintProvider, PrntvptError> {
    if version != 1 {
        return Err(PrntvptError::InvalidArgument);
    }
    pt_open_provider_ex(backend, printer, 1, 1).map(|(provider, _)| provider)
}

/// Implements `PTOpenProviderEx`: any nonzero maximum is accepted and Wine reports version 1.
///
/// # Errors
/// Returns [`PrntvptError::InvalidArgument`] for a zero maximum version, or the backend's open error.
pub fn pt_open_provider_ex<B: PrinterBackend + ?Sized>(
    backend: &B,
    printer: &str,
    max_version: u32,
    _preferred_version: u32,
) -> Result<(PrintProvider, u32), PrntvptError> {
    if max_version == 0 {
        return Err(PrntvptError::InvalidArgument);
    }
    Ok((PrintProvider::open(backend, printer)?, 1))
}

/// Implements the `BindPTProviderThunk` forward to `PTOpenProviderEx`.
///
/// # Errors
/// Returns the same errors as [`pt_open_provider_ex`].
pub fn bind_pt_provider_thunk<B: PrinterBackend + ?Sized>(
    backend: &B,
    printer: &str,
    max_version: u32,
    preferred_version: u32,
) -> Result<(PrintProvider, u32), PrntvptError> {
    pt_open_provider_ex(backend, printer, max_version, preferred_version)
}

/// Implements `PTCloseProvider` and its `UnbindPTProviderThunk` forward.
///
/// # Errors
/// Returns [`PrntvptError::InvalidHandle`] for a missing, closed, or wrong-thread provider.
pub fn pt_close_provider(provider: Option<&mut PrintProvider>) -> Result<(), PrntvptError> {
    provider.ok_or(PrntvptError::InvalidHandle)?.close()
}

/// Implements `UnbindPTProviderThunk`, which forwards to `PTCloseProvider`.
///
/// # Errors
/// Returns the same errors as [`pt_close_provider`].
pub fn unbind_pt_provider_thunk(provider: Option<&mut PrintProvider>) -> Result<(), PrntvptError> {
    pt_close_provider(provider)
}

/// Implements Wine's `PTQuerySchemaVersionSupport` body, which returns `E_NOTIMPL`.
///
/// # Errors
/// Always returns [`PrntvptError::NotImplemented`], matching Wine's implementation.
pub fn pt_query_schema_version_support(_printer: &str) -> Result<u32, PrntvptError> {
    Err(PrntvptError::NotImplemented)
}

/// Implements `PTReleaseMemory` for memory owned by the safe API.
#[must_use]
pub fn pt_release_memory(memory: Option<Vec<u8>>) -> i32 {
    drop(memory);
    crate::S_OK
}
