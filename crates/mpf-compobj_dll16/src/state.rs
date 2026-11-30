/// `E_NOTIMPL` returned by the two explicitly unimplemented C bodies.
pub const E_NOTIMPL: i32 = 0x8000_4001u32 as i32;
/// `Table_ETask` is a 62-WORD static array in Wine's compobj.c.
pub const ETASK_TABLE_WORDS: usize = 62;

/// Portable model of the two process-static variables used by `LookupETask16` and `SetETask16`.
///
/// The C array is zero-initialized and `SetETask16` never writes its `p` parameter, so its value
/// remains zero for the lifetime of this model as well.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ETaskState {
    h_etask: u16,
    table_etask: [u16; ETASK_TABLE_WORDS],
}

impl Default for ETaskState {
    fn default() -> Self {
        Self {
            h_etask: 0,
            table_etask: [0; ETASK_TABLE_WORDS],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LookupETaskResult {
    /// `*hTask` is set to the caller-provided current task on every call.
    pub task: u16,
    /// The C function copies all 62 words only when current task equals the previously set task.
    pub copied_table: Option<[u16; ETASK_TABLE_WORDS]>,
}

impl ETaskState {
    /// `SetETask16`: stores the task and ignores the data pointer, returning zero.
    pub fn set(&mut self, task: u16) -> i32 {
        self.h_etask = task;
        0
    }

    /// `LookupETask16`: sets the task output, optionally copies `Table_ETask`, and returns zero.
    pub fn lookup(&self, current_task: u16) -> LookupETaskResult {
        LookupETaskResult {
            task: current_task,
            copied_table: (current_task == self.h_etask).then_some(self.table_etask),
        }
    }
}

pub fn set_etask(state: &mut ETaskState, task: u16) -> i32 {
    state.set(task)
}

pub fn lookup_etask(state: &ETaskState, current_task: u16) -> LookupETaskResult {
    state.lookup(current_task)
}

/// `CoRegisterClassObject16` is a FIXME stub that returns integer zero.
pub fn co_register_class_object() -> i32 {
    0
}

/// `CoRevokeClassObject16` is a FIXME stub that returns integer zero.
pub fn co_revoke_class_object() -> i32 {
    0
}

/// `CoRegisterMessageFilter16` is a FIXME stub that returns integer zero.
pub fn co_register_message_filter() -> i32 {
    0
}

/// `CoLockObjectExternal16` is a FIXME stub that returns `S_OK` (zero).
pub fn co_lock_object_external() -> i32 {
    0
}

/// `CoGetState16` writes a null state handle and returns `S_OK`.
pub fn co_get_state(state: &mut u32) -> i32 {
    *state = 0;
    0
}

/// `COMPOBJ_DllEntryPoint` accepts all initialization parameters and always returns TRUE.
pub fn dll_entry_point(
    _reason: u32,
    _instance: u16,
    _data_segment: u16,
    _heap_size: u16,
    _reserved1: u32,
    _reserved2: u16,
) -> bool {
    true
}

/// `CallObjectInWOW` is a FIXME stub whose C body returns integer zero.
pub fn call_object_in_wow(_first: usize, _second: usize) -> i32 {
    0
}

/// `CoCreateInstance16` is a FIXME stub that returns `E_NOTIMPL`.
pub fn co_create_instance() -> i32 {
    E_NOTIMPL
}

/// `CoDisconnectObject16` is a FIXME stub that returns `E_NOTIMPL`.
pub fn co_disconnect_object() -> i32 {
    E_NOTIMPL
}
