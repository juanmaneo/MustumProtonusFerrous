//! Portable behavioral model of Wine 11.22's `dlls/gphoto2.ds`.
//!
//! The port covers the exported `DS_Entry` triplet routing, TWAIN control-state
//! transitions, capability logic, JPEG file-list rules, and the data layout of
//! memory/native image transfers. Calls into libgphoto2, Win32, the registry,
//! the DSM callback, and libjpeg are represented by caller-supplied values; no
//! camera, UI, global-memory handle, or OS resource is accessed here.
//!
//! Source-derived behavior is implemented in [`capability`], [`files`], and
//! [`image`]. The only spec export is [`DS_ENTRY_EXPORT`].

pub mod capability;
pub mod files;
pub mod image;

pub use capability::{capability, CapabilityAction, CapabilityInput, CapabilityOutput, Container};
pub use files::{
    camera_file_list, file_name_into, is_supported_jpeg, open_camera_file, CameraBackendError,
    CameraFile, CameraFileReader, CameraFileType, CameraFolder, FileAccessStatus, OpenedCameraFile,
};
pub use image::{DecodedImage, ImageInfo, ImageSession, MemoryTransfer, NativeDib};

/// The sole `gphoto2.ds.spec` export.
pub const DS_ENTRY_EXPORT: &str = "DS_Entry";

pub const DG_CONTROL: u32 = 0x0001;
pub const DG_IMAGE: u32 = 0x0002;
pub const DG_AUDIO: u32 = 0x0004;

pub const DAT_NULL: u16 = 0x0000;
pub const DAT_CAPABILITY: u16 = 0x0001;
pub const DAT_EVENT: u16 = 0x0002;
pub const DAT_IDENTITY: u16 = 0x0003;
pub const DAT_PENDINGXFERS: u16 = 0x0005;
pub const DAT_SETUPMEMXFER: u16 = 0x0006;
pub const DAT_SETUPFILEXFER: u16 = 0x0007;
pub const DAT_STATUS: u16 = 0x0008;
pub const DAT_USERINTERFACE: u16 = 0x0009;
pub const DAT_XFERGROUP: u16 = 0x000a;
pub const DAT_CUSTOMDSDATA: u16 = 0x000c;
pub const DAT_FILESYSTEM: u16 = 0x000e;
pub const DAT_PASSTHRU: u16 = 0x000f;
pub const DAT_IMAGEINFO: u16 = 0x0101;
pub const DAT_IMAGELAYOUT: u16 = 0x0102;
pub const DAT_IMAGEMEMXFER: u16 = 0x0103;
pub const DAT_IMAGENATIVEXFER: u16 = 0x0104;
pub const DAT_IMAGEFILEXFER: u16 = 0x0105;
pub const DAT_CIECOLOR: u16 = 0x0106;
pub const DAT_GRAYRESPONSE: u16 = 0x0107;
pub const DAT_RGBRESPONSE: u16 = 0x0108;
pub const DAT_JPEGCOMPRESSION: u16 = 0x0109;
pub const DAT_PALETTE8: u16 = 0x010a;
pub const DAT_EXTIMAGEINFO: u16 = 0x010b;
pub const DAT_ENTRYPOINT: u16 = 0x0403;

pub const MSG_NULL: u16 = 0x0000;
pub const MSG_GET: u16 = 0x0001;
pub const MSG_GETCURRENT: u16 = 0x0002;
pub const MSG_GETDEFAULT: u16 = 0x0003;
pub const MSG_SET: u16 = 0x0006;
pub const MSG_RESET: u16 = 0x0007;
pub const MSG_QUERYSUPPORT: u16 = 0x0008;
pub const MSG_XFERREADY: u16 = 0x0101;
pub const MSG_CLOSEDSREQ: u16 = 0x0102;
pub const MSG_OPENDS: u16 = 0x0401;
pub const MSG_CLOSEDS: u16 = 0x0402;
pub const MSG_DISABLEDS: u16 = 0x0501;
pub const MSG_ENABLEDS: u16 = 0x0502;
pub const MSG_ENABLEDSUIONLY: u16 = 0x0503;
pub const MSG_PROCESSEVENT: u16 = 0x0601;
pub const MSG_ENDXFER: u16 = 0x0701;
pub const MSG_CHANGEDIRECTORY: u16 = 0x0801;
pub const MSG_CREATEDIRECTORY: u16 = 0x0802;
pub const MSG_DELETE: u16 = 0x0803;
pub const MSG_FORMATMEDIA: u16 = 0x0804;
pub const MSG_GETCLOSE: u16 = 0x0805;
pub const MSG_GETFIRSTFILE: u16 = 0x0806;
pub const MSG_GETINFO: u16 = 0x0807;
pub const MSG_GETNEXTFILE: u16 = 0x0808;
pub const MSG_RENAME: u16 = 0x0809;
pub const MSG_PASSTHRU: u16 = 0x0901;

pub const TWRC_SUCCESS: u16 = 0;
pub const TWRC_FAILURE: u16 = 1;
pub const TWRC_NOTDSEVENT: u16 = 5;
pub const TWRC_XFERDONE: u16 = 6;

pub const TWCC_SUCCESS: u16 = 0;
pub const TWCC_OPERATIONERROR: u16 = 5;
pub const TWCC_BADPROTOCOL: u16 = 9;
pub const TWCC_BADVALUE: u16 = 10;
pub const TWCC_SEQERROR: u16 = 11;
pub const TWCC_CAPUNSUPPORTED: u16 = 13;
pub const TWCC_CAPBADOPERATION: u16 = 14;
pub const TWCC_LOWMEMORY: u16 = 2;
pub const TWCP_NONE: u16 = 0;

pub const STATE_CLOSED: u16 = 0;
pub const STATE_OPEN: u16 = 4;
pub const STATE_ENABLED: u16 = 5;
pub const STATE_TRANSFER_READY: u16 = 6;
pub const STATE_TRANSFERRING: u16 = 7;

pub const TWON_DONTCARE16: u16 = 0xffff;
pub const TWON_ONEVALUE: u16 = 5;
pub const TWMF_HANDLE: u32 = 0x10;
pub const TWSX_NATIVE: u32 = 0;
pub const TWSX_MEMORY: u32 = 2;
pub const TWPT_RGB: u16 = 2;
pub const TWPF_CHOCOLATE: u16 = 0;
pub const TWPF_VANILLA: u16 = 1;
pub const TWUN_INCHES: u16 = 0;
pub const TWUN_PIXELS: u16 = 5;

/// The data-source state is TWAIN state 3 before open, and 4-7 while open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceState {
    pub current_state: u16,
    pub condition_code: u16,
    pub transfer_mechanism: u32,
    pub pixel_type: u16,
    pub pixel_flavor: u16,
    pub file_count: u32,
    pub download_count: u32,
    pub progress_window_open: bool,
    pub dsm_entry_installed: bool,
}

impl Default for SourceState {
    fn default() -> Self {
        Self {
            current_state: STATE_CLOSED,
            condition_code: TWCC_SUCCESS,
            transfer_mechanism: TWSX_MEMORY,
            pixel_type: TWPT_RGB,
            pixel_flavor: TWPF_CHOCOLATE,
            file_count: 0,
            download_count: 0,
            progress_window_open: false,
            dsm_entry_installed: false,
        }
    }
}

/// Identity fields used by the portable part of open-state initialization.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Identity {
    pub id: u32,
    pub manufacturer: String,
    pub product_family: String,
    pub product_name: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TwainEvent {
    pub message: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PendingTransfers {
    pub count: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TwainStatus {
    pub condition_code: u16,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SetupMemXfer {
    pub min_buf_size: u32,
    pub max_buf_size: u32,
    pub preferred: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UserInterface {
    pub show_ui: bool,
    /// Result of Wine's `DoCameraUI`; ignored when `show_ui` is false.
    pub camera_ui_accepted: bool,
    /// Count returned by the external gphoto2 file-list call.
    pub file_count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Data {
    None,
    IdentityOpen {
        app: Identity,
        source: Identity,
        backend_open_succeeded: bool,
    },
    Event(TwainEvent),
    PendingTransfers(PendingTransfers),
    Status(TwainStatus),
    SetupMemXfer(SetupMemXfer),
    UserInterface(UserInterface),
    Capability(CapabilityInput),
    EntryPoint,
    ImageInfo {
        decoded_image: Option<DecodedImage>,
        result: Option<ImageInfo>,
    },
    ImageMemoryTransfer {
        decoded_image: Option<DecodedImage>,
        buffer: Vec<u8>,
        result: Option<MemoryTransfer>,
    },
    ImageNativeTransfer {
        decoded_image: Option<DecodedImage>,
        result: Option<NativeDib>,
    },
}

/// Notifications that Wine sends to the application through the DSM entrypoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notification {
    CloseSourceRequested,
    TransferReady,
}

/// Portable state of the camera data source. `download_flags` has one entry per
/// camera file and tracks which photos are selected / have not yet been consumed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gphoto2DataSource {
    pub state: SourceState,
    pub source_identity: Identity,
    pub app_identity: Identity,
    pub download_flags: Vec<bool>,
    pub notifications: Vec<Notification>,
    pub image_session: ImageSession,
}

impl Gphoto2DataSource {
    pub fn new() -> Self {
        Self::default()
    }

    /// Models the successful `GPHOTO2_OpenDS` setup after the backend opens.
    /// The caller supplies whether the libgphoto2 open succeeded.
    pub fn open(&mut self, app: Identity, source: Identity, backend_open_succeeded: bool) -> u16 {
        if !backend_open_succeeded {
            return TWRC_FAILURE;
        }
        self.state.file_count = 0;
        self.state.download_count = 0;
        self.state.current_state = STATE_OPEN;
        self.state.condition_code = TWCC_SUCCESS;
        self.state.pixel_flavor = TWPF_CHOCOLATE;
        self.state.pixel_type = TWPT_RGB;
        self.state.transfer_mechanism = TWSX_MEMORY;
        self.source_identity = source;
        self.app_identity = app;
        TWRC_SUCCESS
    }

    /// Performs Wine's `DS_Entry` triplet routing and the state-only effects.
    /// Data which crosses an OS/library boundary is passed in `data` or exposed
    /// by a dedicated method. An incompatible payload is treated as a failed
    /// operation, rather than dereferenced as the C implementation would do.
    pub fn dispatch(&mut self, dg: u32, dat: u16, msg: u16, data: &mut Data) -> u16 {
        match dg {
            DG_CONTROL => self.dispatch_control(dat, msg, data),
            DG_IMAGE => self.dispatch_image(dat, msg, data),
            DG_AUDIO => {
                self.state.condition_code = TWCC_BADPROTOCOL;
                TWRC_FAILURE
            }
            _ => {
                self.state.condition_code = TWCC_BADPROTOCOL;
                TWRC_FAILURE
            }
        }
    }

    fn dispatch_control(&mut self, dat: u16, msg: u16, data: &mut Data) -> u16 {
        match dat {
            DAT_IDENTITY => match msg {
                MSG_OPENDS => match data {
                    Data::IdentityOpen {
                        app,
                        source,
                        backend_open_succeeded,
                    } => self.open(app.clone(), source.clone(), *backend_open_succeeded),
                    _ => TWRC_FAILURE,
                },
                MSG_CLOSEDS => TWRC_SUCCESS,
                MSG_GET => TWRC_SUCCESS,
                _ => TWRC_SUCCESS,
            },
            DAT_CAPABILITY => match (msg, data) {
                (
                    MSG_GET | MSG_GETCURRENT | MSG_GETDEFAULT | MSG_RESET,
                    Data::Capability(input),
                ) => {
                    if !(STATE_OPEN..=STATE_TRANSFERRING).contains(&self.state.current_state) {
                        self.state.condition_code = TWCC_SEQERROR;
                        return TWRC_FAILURE;
                    }
                    let result = capability(
                        input.cap,
                        input.action,
                        input.container.clone(),
                        self.state.transfer_mechanism,
                        self.state.pixel_type,
                        self.state.pixel_flavor,
                    );
                    self.state.transfer_mechanism = result.transfer_mechanism;
                    self.state.pixel_type = result.pixel_type;
                    self.state.pixel_flavor = result.pixel_flavor;
                    self.state.condition_code = result.condition_code;
                    input.output = result.output;
                    if result.condition_code == TWCC_SUCCESS {
                        TWRC_SUCCESS
                    } else {
                        TWRC_FAILURE
                    }
                }
                (MSG_SET, Data::Capability(input)) => {
                    if self.state.current_state != STATE_OPEN {
                        self.state.condition_code = TWCC_SEQERROR;
                        return TWRC_FAILURE;
                    }
                    let result = capability(
                        input.cap,
                        input.action,
                        input.container.clone(),
                        self.state.transfer_mechanism,
                        self.state.pixel_type,
                        self.state.pixel_flavor,
                    );
                    self.state.transfer_mechanism = result.transfer_mechanism;
                    self.state.pixel_type = result.pixel_type;
                    self.state.pixel_flavor = result.pixel_flavor;
                    self.state.condition_code = result.condition_code;
                    input.output = result.output;
                    if result.condition_code == TWCC_SUCCESS {
                        TWRC_SUCCESS
                    } else {
                        TWRC_FAILURE
                    }
                }
                (MSG_QUERYSUPPORT, _) => TWRC_FAILURE,
                _ => TWRC_FAILURE,
            },
            DAT_ENTRYPOINT => {
                if msg == MSG_SET && matches!(data, Data::EntryPoint) {
                    self.state.dsm_entry_installed = true;
                    TWRC_SUCCESS
                } else {
                    TWRC_FAILURE
                }
            }
            DAT_EVENT => {
                if msg != MSG_PROCESSEVENT {
                    return TWRC_FAILURE;
                }
                let Data::Event(event) = data else {
                    return TWRC_FAILURE;
                };
                if !(STATE_ENABLED..=STATE_TRANSFERRING).contains(&self.state.current_state) {
                    self.state.condition_code = TWCC_SEQERROR;
                    return TWRC_FAILURE;
                }
                event.message = MSG_NULL;
                self.state.condition_code = TWCC_SUCCESS;
                TWRC_NOTDSEVENT
            }
            DAT_PENDINGXFERS => match msg {
                MSG_GET => {
                    let Data::PendingTransfers(pending) = data else {
                        return TWRC_FAILURE;
                    };
                    if !(STATE_OPEN..=STATE_TRANSFERRING).contains(&self.state.current_state) {
                        self.state.condition_code = TWCC_SEQERROR;
                        return TWRC_FAILURE;
                    }
                    pending.count = self.state.download_count as u16;
                    self.state.condition_code = TWCC_SUCCESS;
                    TWRC_SUCCESS
                }
                MSG_ENDXFER => {
                    let Data::PendingTransfers(pending) = data else {
                        return TWRC_FAILURE;
                    };
                    if self.state.current_state != STATE_TRANSFER_READY
                        && self.state.current_state != STATE_TRANSFERRING
                    {
                        self.state.condition_code = TWCC_SEQERROR;
                        return TWRC_FAILURE;
                    }
                    self.state.download_count = self.state.download_count.wrapping_sub(1);
                    pending.count = self.state.download_count as u16;
                    if pending.count != 0 {
                        self.state.current_state = STATE_TRANSFER_READY;
                    } else {
                        self.state.current_state = STATE_ENABLED;
                        self.notifications.push(Notification::CloseSourceRequested);
                        self.state.progress_window_open = false;
                    }
                    self.state.condition_code = TWCC_SUCCESS;
                    TWRC_SUCCESS
                }
                MSG_RESET => {
                    let Data::PendingTransfers(pending) = data else {
                        return TWRC_FAILURE;
                    };
                    if self.state.current_state != STATE_TRANSFER_READY {
                        self.state.condition_code = TWCC_SEQERROR;
                        return TWRC_FAILURE;
                    }
                    pending.count = 0;
                    self.state.current_state = STATE_ENABLED;
                    self.state.condition_code = TWCC_SUCCESS;
                    TWRC_SUCCESS
                }
                _ => TWRC_FAILURE,
            },
            DAT_SETUPMEMXFER => {
                if msg != MSG_GET {
                    return TWRC_FAILURE;
                }
                let Data::SetupMemXfer(setup) = data else {
                    return TWRC_FAILURE;
                };
                setup.min_buf_size = 20_000;
                setup.max_buf_size = 80_000;
                setup.preferred = 40_000;
                TWRC_SUCCESS
            }
            DAT_STATUS => {
                if msg != MSG_GET {
                    return TWRC_FAILURE;
                }
                let Data::Status(status) = data else {
                    return TWRC_FAILURE;
                };
                status.condition_code = self.state.condition_code;
                self.state.condition_code = TWCC_SUCCESS;
                TWRC_SUCCESS
            }
            DAT_USERINTERFACE => self.dispatch_ui(msg, data),
            DAT_CUSTOMDSDATA | DAT_FILESYSTEM | DAT_PASSTHRU | DAT_SETUPFILEXFER
            | DAT_XFERGROUP => {
                // The routines reached by these recognized operations are stubs
                // that return TWRC_FAILURE without changing activeDS.twCC.
                TWRC_FAILURE
            }
            _ => TWRC_FAILURE,
        }
    }

    fn dispatch_ui(&mut self, msg: u16, data: &mut Data) -> u16 {
        match msg {
            MSG_DISABLEDS => {
                if self.state.current_state != STATE_ENABLED {
                    self.state.condition_code = TWCC_SEQERROR;
                    return TWRC_FAILURE;
                }
                self.state.current_state = STATE_OPEN;
                self.state.condition_code = TWCC_SUCCESS;
                TWRC_SUCCESS
            }
            MSG_ENABLEDS => {
                let Data::UserInterface(ui) = data else {
                    return TWRC_FAILURE;
                };
                // Wine loads the list and allocates/reset flags before checking state.
                self.state.file_count = ui.file_count;
                self.download_flags = vec![false; ui.file_count as usize];
                self.state.download_count = 0;
                if self.state.current_state != STATE_OPEN {
                    self.state.condition_code = TWCC_SEQERROR;
                    return TWRC_FAILURE;
                }
                self.state.current_state = STATE_ENABLED;
                if ui.show_ui {
                    if ui.camera_ui_accepted {
                        // The FIXME in the UI says the UI should mark selected
                        // files; current code instead reports ready immediately.
                        self.notifications.push(Notification::TransferReady);
                        self.state.current_state = STATE_TRANSFER_READY;
                    } else {
                        self.notifications.push(Notification::CloseSourceRequested);
                    }
                } else {
                    self.notifications.push(Notification::TransferReady);
                    self.state.current_state = STATE_TRANSFER_READY;
                }
                self.state.condition_code = TWCC_SUCCESS;
                TWRC_SUCCESS
            }
            MSG_ENABLEDSUIONLY => {
                if self.state.current_state != STATE_OPEN {
                    self.state.condition_code = TWCC_SEQERROR;
                    return TWRC_FAILURE;
                }
                self.state.current_state = STATE_ENABLED;
                self.state.condition_code = TWCC_SUCCESS;
                TWRC_SUCCESS
            }
            _ => TWRC_FAILURE,
        }
    }

    fn dispatch_image(&mut self, dat: u16, msg: u16, data: &mut Data) -> u16 {
        match (dat, msg, data) {
            (
                DAT_IMAGEINFO,
                MSG_GET,
                Data::ImageInfo {
                    decoded_image,
                    result,
                },
            ) => {
                let mut session = std::mem::take(&mut self.image_session);
                let (return_code, image_info) = session.image_info(self, decoded_image.take());
                *result = image_info;
                self.image_session = session;
                return_code
            }
            (
                DAT_IMAGEMEMXFER,
                MSG_GET,
                Data::ImageMemoryTransfer {
                    decoded_image,
                    buffer,
                    result,
                },
            ) => {
                let mut session = std::mem::take(&mut self.image_session);
                if session.image.is_none() {
                    if let Some(image) = decoded_image.take() {
                        if session.load_next(self, image) != TWRC_SUCCESS {
                            *result = None;
                            self.image_session = session;
                            return TWRC_FAILURE;
                        }
                    }
                }
                let transfer = session.memory_transfer(self, buffer);
                let return_code = transfer.return_code;
                *result = Some(transfer);
                self.image_session = session;
                return_code
            }
            (
                DAT_IMAGENATIVEXFER,
                MSG_GET,
                Data::ImageNativeTransfer {
                    decoded_image,
                    result,
                },
            ) => {
                let mut session = std::mem::take(&mut self.image_session);
                if session.image.is_none() {
                    if let Some(image) = decoded_image.take() {
                        if session.load_next(self, image) != TWRC_SUCCESS {
                            *result = None;
                            self.image_session = session;
                            return TWRC_FAILURE;
                        }
                    }
                }
                let (return_code, dib) = session.native_dib(self);
                *result = dib;
                self.image_session = session;
                return_code
            }
            (DAT_CIECOLOR | DAT_EXTIMAGEINFO | DAT_IMAGEFILEXFER, MSG_GET, _)
            | (DAT_GRAYRESPONSE | DAT_RGBRESPONSE, MSG_RESET | MSG_SET, _)
            | (
                DAT_IMAGELAYOUT | DAT_JPEGCOMPRESSION | DAT_PALETTE8,
                MSG_GET | MSG_GETCURRENT | MSG_GETDEFAULT | MSG_RESET | MSG_SET,
                _,
            ) => TWRC_FAILURE,
            _ => {
                self.state.condition_code = TWCC_BADPROTOCOL;
                TWRC_FAILURE
            }
        }
    }

    /// `GPHOTO2_PendingXfersEndXfer` completes transfer bookkeeping after the
    /// image module reports `TWRC_XFERDONE`.
    pub fn end_transfer(&mut self, pending: &mut PendingTransfers) -> u16 {
        let result = self.dispatch(
            DG_CONTROL,
            DAT_PENDINGXFERS,
            MSG_ENDXFER,
            &mut Data::PendingTransfers(*pending),
        );
        if result == TWRC_SUCCESS {
            pending.count = self.state.download_count as u16;
        }
        result
    }

    /// Selects every photo, matching the camera UI's Import All and Skip UI paths.
    pub fn select_all_files(&mut self) -> bool {
        self.download_flags.fill(true);
        self.state.download_count = self.state.file_count;
        self.state.download_count > 0
    }
}

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
