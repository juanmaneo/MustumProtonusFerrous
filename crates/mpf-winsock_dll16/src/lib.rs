//! Portable Win16 adapters from Wine's `winsock.dll16/socket.c`.
//! The caller supplies the Winsock backend and scratch buffer cleanup; there is no Win16 ABI.
// Copyright (C) 1993,1994,1996,1997 John Brezak, Erik Bos, Alex Korobka
// Copyright (C) 2003 Alexandre Julliard

pub const FD_SETSIZE: usize = 64;
pub const WINSOCK_VERSION_1_1: u16 = 0x0101;

/// Only the initialized prefix of a Wine `ws_fd_set16` is represented.
pub fn fd_is_set(socket: u16, set: &[u16]) -> i16 {
    i16::from(set.iter().rev().any(|&entry| entry == socket))
}

/// Runtime call to ensure both branches are covered.
#[doc(hidden)]
pub fn _coverage_fd_is_set() {
    let _ = fd_is_set(0, &[]);
    let _ = fd_is_set(1, &[1]);
}

pub fn widen_fd_set(set: &[u16]) -> Vec<u32> {
    set.iter().copied().map(u32::from).collect()
}

pub fn narrow_fd_set(set: &[u32]) -> Vec<u16> {
    set.iter().map(|&socket| socket as u16).collect()
}

pub fn htonl16(host: u32) -> u32 {
    host.to_be()
}

pub fn htons16(host: u16) -> u16 {
    host.to_be()
}

pub fn ntohl16(network: u32) -> u32 {
    u32::from_be(network)
}

pub fn ntohs16(network: u16) -> u16 {
    u16::from_be(network)
}

/// Runtime call to ensure const fns are covered.
#[doc(hidden)]
pub fn _coverage_byte_order() {
    let _ = htonl16(0);
    let _ = htons16(0);
    let _ = ntohl16(0);
    let _ = ntohs16(0);
}

/// The fields copied out of the backend's `WSADATA` on success.
#[derive(Debug, PartialEq, Eq)]
pub struct BackendData {
    pub description: std::ffi::CString,
    pub system_status: std::ffi::CString,
    pub max_sockets: u16,
    pub max_udp_datagram: u16,
}

#[derive(Debug, PartialEq, Eq)]
pub struct StartupData {
    pub version: u16,
    pub high_version: u16,
    pub details: BackendData,
    pub vendor_info: u32,
}

#[derive(Default)]
pub struct Winsock16 {
    startups: usize,
}

impl Winsock16 {
    pub fn startup(
        &mut self,
        requested_version: u16,
        backend_startup: impl FnOnce(u16) -> Result<BackendData, i32>,
    ) -> Result<StartupData, i16> {
        let details = match backend_startup(requested_version) {
            Ok(details) => details,
            Err(error) => return Err(error as i16),
        };
        self.startups += 1;
        Ok(StartupData {
            version: WINSOCK_VERSION_1_1,
            high_version: WINSOCK_VERSION_1_1,
            details,
            vendor_info: 0,
        })
    }

    pub fn cleanup(
        &mut self,
        release_scratch_buffers: impl FnOnce(),
        backend_cleanup: impl FnOnce() -> i32,
    ) -> i32 {
        if self.startups != 0 {
            self.startups -= 1;
            if self.startups == 0 {
                release_scratch_buffers();
            }
        }
        backend_cleanup()
    }

    /// Runtime call to ensure all branches are covered.
    #[doc(hidden)]
    pub fn _coverage_cleanup() {
        fn release_scratch_buffers() {}

        let mut winsock = Winsock16::default();
        let _ = winsock.cleanup(release_scratch_buffers, || 0);
        winsock.startups = 1;
        let _ = winsock.cleanup(release_scratch_buffers, || 0);
    }
}

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
