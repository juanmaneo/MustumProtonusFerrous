//! Process heap of the oracle harness, mirrored in Rust. Handles count up from 1; 0 is never issued.

use mpf_netutils::{ProcessHeap, ERROR_INVALID_PARAMETER};

/// `ERROR_NOT_ENOUGH_MEMORY` from `include/winerror.h`.
pub const ERROR_NOT_ENOUGH_MEMORY: u32 = 8;

#[derive(Default)]
pub struct FakeHeap {
    pub live: Vec<(u32, usize)>,
    pub next: u32,
    pub fail_alloc: bool,
    last_error: u32,
}

impl FakeHeap {
    fn fail_with<T>(&mut self, code: u32, value: T) -> T {
        self.last_error = code;
        value
    }
}

impl ProcessHeap for FakeHeap {
    type Block = u32;

    fn alloc(&mut self, size: usize) -> Option<u32> {
        if self.fail_alloc {
            return self.fail_with(ERROR_NOT_ENOUGH_MEMORY, None);
        }
        self.next += 1;
        self.live.push((self.next, size));
        Some(self.next)
    }

    fn realloc(&mut self, block: u32, size: usize) -> Option<u32> {
        if self.fail_alloc {
            return self.fail_with(ERROR_NOT_ENOUGH_MEMORY, None);
        }
        match self.live.iter_mut().find(|(handle, _)| *handle == block) {
            Some(entry) => {
                entry.1 = size;
                Some(block)
            }
            None => self.fail_with(ERROR_INVALID_PARAMETER, None),
        }
    }

    fn free(&mut self, block: Option<u32>) -> bool {
        let Some(block) = block else {
            return true;
        };
        match self.live.iter().position(|&(handle, _)| handle == block) {
            Some(index) => {
                self.live.swap_remove(index);
                true
            }
            None => self.fail_with(ERROR_INVALID_PARAMETER, false),
        }
    }

    fn size(&mut self, block: u32) -> usize {
        match self.live.iter().find(|&&(handle, _)| handle == block) {
            Some(&(_, size)) => size,
            None => self.fail_with(ERROR_INVALID_PARAMETER, usize::MAX),
        }
    }

    fn last_error(&self) -> u32 {
        self.last_error
    }
}
