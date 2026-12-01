//! Explicit export aliases and forward targets from Wine’s `dlls/msvcr120/msvcr120.spec`.

/// One export and its explicit implementation or forward target.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExportTarget {
    /// The name exported by `msvcr120.dll`.
    pub export: &'static str,
    /// The aliased implementation name or `module.symbol` forward target.
    pub target: &'static str,
}

/// Explicit alias, alternate implementation, and forward mappings in spec order.
pub const EXPORT_TARGETS: &[ExportTarget] = &[
    ExportTarget {
        export: "??0?$_SpinWait@$00@details@Concurrency@@QAA@P6AXXZ@Z",
        target: "SpinWait_ctor_yield",
    },
    ExportTarget {
        export: "??0?$_SpinWait@$00@details@Concurrency@@QAE@P6AXXZ@Z",
        target: "SpinWait_ctor_yield",
    },
    ExportTarget {
        export: "??0?$_SpinWait@$00@details@Concurrency@@QEAA@P6AXXZ@Z",
        target: "SpinWait_ctor_yield",
    },
    ExportTarget {
        export: "??0?$_SpinWait@$0A@@details@Concurrency@@QAA@P6AXXZ@Z",
        target: "SpinWait_ctor",
    },
    ExportTarget {
        export: "??0?$_SpinWait@$0A@@details@Concurrency@@QAE@P6AXXZ@Z",
        target: "SpinWait_ctor",
    },
    ExportTarget {
        export: "??0?$_SpinWait@$0A@@details@Concurrency@@QEAA@P6AXXZ@Z",
        target: "SpinWait_ctor",
    },
    ExportTarget {
        export: "??0SchedulerPolicy@Concurrency@@QAA@IZZ",
        target: "SchedulerPolicy_ctor_policies",
    },
    ExportTarget {
        export: "??0SchedulerPolicy@Concurrency@@QEAA@_KZZ",
        target: "SchedulerPolicy_ctor_policies",
    },
    ExportTarget {
        export: "??0SchedulerPolicy@Concurrency@@QAA@ABV01@@Z",
        target: "SchedulerPolicy_copy_ctor",
    },
    ExportTarget {
        export: "??0SchedulerPolicy@Concurrency@@QAE@ABV01@@Z",
        target: "SchedulerPolicy_copy_ctor",
    },
    ExportTarget {
        export: "??0SchedulerPolicy@Concurrency@@QEAA@AEBV01@@Z",
        target: "SchedulerPolicy_copy_ctor",
    },
    ExportTarget {
        export: "??0SchedulerPolicy@Concurrency@@QAA@XZ",
        target: "SchedulerPolicy_ctor",
    },
    ExportTarget {
        export: "??0SchedulerPolicy@Concurrency@@QAE@XZ",
        target: "SchedulerPolicy_ctor",
    },
    ExportTarget {
        export: "??0SchedulerPolicy@Concurrency@@QEAA@XZ",
        target: "SchedulerPolicy_ctor",
    },
    ExportTarget {
        export: "??0_Cancellation_beacon@details@Concurrency@@QAA@XZ",
        target: "_Cancellation_beacon_ctor",
    },
    ExportTarget {
        export: "??0_Cancellation_beacon@details@Concurrency@@QAE@XZ",
        target: "_Cancellation_beacon_ctor",
    },
    ExportTarget {
        export: "??0_Cancellation_beacon@details@Concurrency@@QEAA@XZ",
        target: "_Cancellation_beacon_ctor",
    },
    ExportTarget {
        export: "??0_Condition_variable@details@Concurrency@@QAA@XZ",
        target: "_Condition_variable_ctor",
    },
    ExportTarget {
        export: "??0_Condition_variable@details@Concurrency@@QAE@XZ",
        target: "_Condition_variable_ctor",
    },
    ExportTarget {
        export: "??0_Condition_variable@details@Concurrency@@QEAA@XZ",
        target: "_Condition_variable_ctor",
    },
    ExportTarget {
        export: "??0_NonReentrantBlockingLock@details@Concurrency@@QAA@XZ",
        target: "_ReentrantBlockingLock_ctor",
    },
    ExportTarget {
        export: "??0_NonReentrantBlockingLock@details@Concurrency@@QAE@XZ",
        target: "_ReentrantBlockingLock_ctor",
    },
    ExportTarget {
        export: "??0_NonReentrantBlockingLock@details@Concurrency@@QEAA@XZ",
        target: "_ReentrantBlockingLock_ctor",
    },
    ExportTarget {
        export: "??0_NonReentrantPPLLock@details@Concurrency@@QAA@XZ",
        target: "_NonReentrantPPLLock_ctor",
    },
    ExportTarget {
        export: "??0_NonReentrantPPLLock@details@Concurrency@@QAE@XZ",
        target: "_NonReentrantPPLLock_ctor",
    },
    ExportTarget {
        export: "??0_NonReentrantPPLLock@details@Concurrency@@QEAA@XZ",
        target: "_NonReentrantPPLLock_ctor",
    },
    ExportTarget {
        export: "??0_ReaderWriterLock@details@Concurrency@@QAA@XZ",
        target: "_ReaderWriterLock_ctor",
    },
    ExportTarget {
        export: "??0_ReaderWriterLock@details@Concurrency@@QAE@XZ",
        target: "_ReaderWriterLock_ctor",
    },
    ExportTarget {
        export: "??0_ReaderWriterLock@details@Concurrency@@QEAA@XZ",
        target: "_ReaderWriterLock_ctor",
    },
    ExportTarget {
        export: "??0_ReentrantBlockingLock@details@Concurrency@@QAA@XZ",
        target: "_ReentrantBlockingLock_ctor",
    },
    ExportTarget {
        export: "??0_ReentrantBlockingLock@details@Concurrency@@QAE@XZ",
        target: "_ReentrantBlockingLock_ctor",
    },
    ExportTarget {
        export: "??0_ReentrantBlockingLock@details@Concurrency@@QEAA@XZ",
        target: "_ReentrantBlockingLock_ctor",
    },
    ExportTarget {
        export: "??0_ReentrantPPLLock@details@Concurrency@@QAA@XZ",
        target: "_ReentrantPPLLock_ctor",
    },
    ExportTarget {
        export: "??0_ReentrantPPLLock@details@Concurrency@@QAE@XZ",
        target: "_ReentrantPPLLock_ctor",
    },
    ExportTarget {
        export: "??0_ReentrantPPLLock@details@Concurrency@@QEAA@XZ",
        target: "_ReentrantPPLLock_ctor",
    },
    ExportTarget {
        export: "??0_Scheduler@details@Concurrency@@QAA@PAVScheduler@2@@Z",
        target: "_Scheduler_ctor_sched",
    },
    ExportTarget {
        export: "??0_Scheduler@details@Concurrency@@QAE@PAVScheduler@2@@Z",
        target: "_Scheduler_ctor_sched",
    },
    ExportTarget {
        export: "??0_Scheduler@details@Concurrency@@QEAA@PEAVScheduler@2@@Z",
        target: "_Scheduler_ctor_sched",
    },
    ExportTarget {
        export: "??0_Scoped_lock@_NonReentrantPPLLock@details@Concurrency@@QAA@AAV123@@Z",
        target: "_NonReentrantPPLLock__Scoped_lock_ctor",
    },
    ExportTarget {
        export: "??0_Scoped_lock@_NonReentrantPPLLock@details@Concurrency@@QAE@AAV123@@Z",
        target: "_NonReentrantPPLLock__Scoped_lock_ctor",
    },
    ExportTarget {
        export: "??0_Scoped_lock@_NonReentrantPPLLock@details@Concurrency@@QEAA@AEAV123@@Z",
        target: "_NonReentrantPPLLock__Scoped_lock_ctor",
    },
    ExportTarget {
        export: "??0_Scoped_lock@_ReentrantPPLLock@details@Concurrency@@QAA@AAV123@@Z",
        target: "_ReentrantPPLLock__Scoped_lock_ctor",
    },
    ExportTarget {
        export: "??0_Scoped_lock@_ReentrantPPLLock@details@Concurrency@@QAE@AAV123@@Z",
        target: "_ReentrantPPLLock__Scoped_lock_ctor",
    },
    ExportTarget {
        export: "??0_Scoped_lock@_ReentrantPPLLock@details@Concurrency@@QEAA@AEAV123@@Z",
        target: "_ReentrantPPLLock__Scoped_lock_ctor",
    },
    ExportTarget {
        export: "??0_StructuredTaskCollection@details@Concurrency@@QAA@PAV_CancellationTokenState@12@@Z",
        target: "_StructuredTaskCollection_ctor",
    },
    ExportTarget {
        export: "??0_StructuredTaskCollection@details@Concurrency@@QAE@PAV_CancellationTokenState@12@@Z",
        target: "_StructuredTaskCollection_ctor",
    },
    ExportTarget {
        export: "??0_StructuredTaskCollection@details@Concurrency@@QEAA@PEAV_CancellationTokenState@12@@Z",
        target: "_StructuredTaskCollection_ctor",
    },
    ExportTarget {
        export: "??0_Timer@details@Concurrency@@IAA@I_N@Z",
        target: "_Timer_ctor",
    },
    ExportTarget {
        export: "??0_Timer@details@Concurrency@@IAE@I_N@Z",
        target: "_Timer_ctor",
    },
    ExportTarget {
        export: "??0_Timer@details@Concurrency@@IEAA@I_N@Z",
        target: "_Timer_ctor",
    },
    ExportTarget {
        export: "??0__non_rtti_object@std@@QAA@ABV01@@Z",
        target: "__non_rtti_object_copy_ctor",
    },
    ExportTarget {
        export: "??0__non_rtti_object@std@@QAE@ABV01@@Z",
        target: "__non_rtti_object_copy_ctor",
    },
    ExportTarget {
        export: "??0__non_rtti_object@std@@QEAA@AEBV01@@Z",
        target: "__non_rtti_object_copy_ctor",
    },
    ExportTarget {
        export: "??0__non_rtti_object@std@@QAA@PBD@Z",
        target: "__non_rtti_object_ctor",
    },
    ExportTarget {
        export: "??0__non_rtti_object@std@@QAE@PBD@Z",
        target: "__non_rtti_object_ctor",
    },
    ExportTarget {
        export: "??0__non_rtti_object@std@@QEAA@PEBD@Z",
        target: "__non_rtti_object_ctor",
    },
    ExportTarget {
        export: "??0bad_cast@std@@AAA@PBQBD@Z",
        target: "bad_cast_ctor",
    },
    ExportTarget {
        export: "??0bad_cast@std@@AAE@PBQBD@Z",
        target: "bad_cast_ctor",
    },
    ExportTarget {
        export: "??0bad_cast@std@@AEAA@PEBQEBD@Z",
        target: "bad_cast_ctor",
    },
    ExportTarget {
        export: "??0bad_cast@std@@QAA@ABV01@@Z",
        target: "bad_cast_copy_ctor",
    },
    ExportTarget {
        export: "??0bad_cast@std@@QAE@ABV01@@Z",
        target: "bad_cast_copy_ctor",
    },
    ExportTarget {
        export: "??0bad_cast@std@@QEAA@AEBV01@@Z",
        target: "bad_cast_copy_ctor",
    },
    ExportTarget {
        export: "??0bad_cast@std@@QAA@PBD@Z",
        target: "bad_cast_ctor_charptr",
    },
    ExportTarget {
        export: "??0bad_cast@std@@QAE@PBD@Z",
        target: "bad_cast_ctor_charptr",
    },
    ExportTarget {
        export: "??0bad_cast@std@@QEAA@PEBD@Z",
        target: "bad_cast_ctor_charptr",
    },
    ExportTarget {
        export: "??0bad_typeid@std@@QAA@ABV01@@Z",
        target: "bad_typeid_copy_ctor",
    },
    ExportTarget {
        export: "??0bad_typeid@std@@QAE@ABV01@@Z",
        target: "bad_typeid_copy_ctor",
    },
    ExportTarget {
        export: "??0bad_typeid@std@@QEAA@AEBV01@@Z",
        target: "bad_typeid_copy_ctor",
    },
    ExportTarget {
        export: "??0bad_typeid@std@@QAA@PBD@Z",
        target: "bad_typeid_ctor",
    },
    ExportTarget {
        export: "??0bad_typeid@std@@QAE@PBD@Z",
        target: "bad_typeid_ctor",
    },
    ExportTarget {
        export: "??0bad_typeid@std@@QEAA@PEBD@Z",
        target: "bad_typeid_ctor",
    },
    ExportTarget {
        export: "??0critical_section@Concurrency@@QAA@XZ",
        target: "critical_section_ctor",
    },
    ExportTarget {
        export: "??0critical_section@Concurrency@@QAE@XZ",
        target: "critical_section_ctor",
    },
    ExportTarget {
        export: "??0critical_section@Concurrency@@QEAA@XZ",
        target: "critical_section_ctor",
    },
    ExportTarget {
        export: "??0event@Concurrency@@QAA@XZ",
        target: "event_ctor",
    },
    ExportTarget {
        export: "??0event@Concurrency@@QAE@XZ",
        target: "event_ctor",
    },
    ExportTarget {
        export: "??0event@Concurrency@@QEAA@XZ",
        target: "event_ctor",
    },
    ExportTarget {
        export: "??0exception@std@@QAA@ABQBD@Z",
        target: "exception_ctor",
    },
    ExportTarget {
        export: "??0exception@std@@QAE@ABQBD@Z",
        target: "exception_ctor",
    },
    ExportTarget {
        export: "??0exception@std@@QEAA@AEBQEBD@Z",
        target: "exception_ctor",
    },
    ExportTarget {
        export: "??0exception@std@@QAA@ABQBDH@Z",
        target: "exception_ctor_noalloc",
    },
    ExportTarget {
        export: "??0exception@std@@QAE@ABQBDH@Z",
        target: "exception_ctor_noalloc",
    },
    ExportTarget {
        export: "??0exception@std@@QEAA@AEBQEBDH@Z",
        target: "exception_ctor_noalloc",
    },
    ExportTarget {
        export: "??0exception@std@@QAA@ABV01@@Z",
        target: "exception_copy_ctor",
    },
    ExportTarget {
        export: "??0exception@std@@QAE@ABV01@@Z",
        target: "exception_copy_ctor",
    },
    ExportTarget {
        export: "??0exception@std@@QEAA@AEBV01@@Z",
        target: "exception_copy_ctor",
    },
    ExportTarget {
        export: "??0exception@std@@QAA@XZ",
        target: "exception_default_ctor",
    },
    ExportTarget {
        export: "??0exception@std@@QAE@XZ",
        target: "exception_default_ctor",
    },
    ExportTarget {
        export: "??0exception@std@@QEAA@XZ",
        target: "exception_default_ctor",
    },
    ExportTarget {
        export: "??0improper_lock@Concurrency@@QAA@PBD@Z",
        target: "improper_lock_ctor_str",
    },
    ExportTarget {
        export: "??0improper_lock@Concurrency@@QAE@PBD@Z",
        target: "improper_lock_ctor_str",
    },
    ExportTarget {
        export: "??0improper_lock@Concurrency@@QEAA@PEBD@Z",
        target: "improper_lock_ctor_str",
    },
    ExportTarget {
        export: "??0improper_lock@Concurrency@@QAA@XZ",
        target: "improper_lock_ctor",
    },
    ExportTarget {
        export: "??0improper_lock@Concurrency@@QAE@XZ",
        target: "improper_lock_ctor",
    },
    ExportTarget {
        export: "??0improper_lock@Concurrency@@QEAA@XZ",
        target: "improper_lock_ctor",
    },
    ExportTarget {
        export: "??0improper_scheduler_attach@Concurrency@@QAA@PBD@Z",
        target: "improper_scheduler_attach_ctor_str",
    },
    ExportTarget {
        export: "??0improper_scheduler_attach@Concurrency@@QAE@PBD@Z",
        target: "improper_scheduler_attach_ctor_str",
    },
    ExportTarget {
        export: "??0improper_scheduler_attach@Concurrency@@QEAA@PEBD@Z",
        target: "improper_scheduler_attach_ctor_str",
    },
    ExportTarget {
        export: "??0improper_scheduler_attach@Concurrency@@QAA@XZ",
        target: "improper_scheduler_attach_ctor",
    },
    ExportTarget {
        export: "??0improper_scheduler_attach@Concurrency@@QAE@XZ",
        target: "improper_scheduler_attach_ctor",
    },
    ExportTarget {
        export: "??0improper_scheduler_attach@Concurrency@@QEAA@XZ",
        target: "improper_scheduler_attach_ctor",
    },
    ExportTarget {
        export: "??0improper_scheduler_detach@Concurrency@@QAA@PBD@Z",
        target: "improper_scheduler_detach_ctor_str",
    },
    ExportTarget {
        export: "??0improper_scheduler_detach@Concurrency@@QAE@PBD@Z",
        target: "improper_scheduler_detach_ctor_str",
    },
    ExportTarget {
        export: "??0improper_scheduler_detach@Concurrency@@QEAA@PEBD@Z",
        target: "improper_scheduler_detach_ctor_str",
    },
    ExportTarget {
        export: "??0improper_scheduler_detach@Concurrency@@QAA@XZ",
        target: "improper_scheduler_detach_ctor",
    },
    ExportTarget {
        export: "??0improper_scheduler_detach@Concurrency@@QAE@XZ",
        target: "improper_scheduler_detach_ctor",
    },
    ExportTarget {
        export: "??0improper_scheduler_detach@Concurrency@@QEAA@XZ",
        target: "improper_scheduler_detach_ctor",
    },
    ExportTarget {
        export: "??0invalid_multiple_scheduling@Concurrency@@QAA@PBD@Z",
        target: "invalid_multiple_scheduling_ctor_str",
    },
    ExportTarget {
        export: "??0invalid_multiple_scheduling@Concurrency@@QAE@PBD@Z",
        target: "invalid_multiple_scheduling_ctor_str",
    },
    ExportTarget {
        export: "??0invalid_multiple_scheduling@Concurrency@@QEAA@PEBD@Z",
        target: "invalid_multiple_scheduling_ctor_str",
    },
    ExportTarget {
        export: "??0invalid_multiple_scheduling@Concurrency@@QAA@XZ",
        target: "invalid_multiple_scheduling_ctor",
    },
    ExportTarget {
        export: "??0invalid_multiple_scheduling@Concurrency@@QAE@XZ",
        target: "invalid_multiple_scheduling_ctor",
    },
    ExportTarget {
        export: "??0invalid_multiple_scheduling@Concurrency@@QEAA@XZ",
        target: "invalid_multiple_scheduling_ctor",
    },
    ExportTarget {
        export: "??0invalid_scheduler_policy_key@Concurrency@@QAA@PBD@Z",
        target: "invalid_scheduler_policy_key_ctor_str",
    },
    ExportTarget {
        export: "??0invalid_scheduler_policy_key@Concurrency@@QAE@PBD@Z",
        target: "invalid_scheduler_policy_key_ctor_str",
    },
    ExportTarget {
        export: "??0invalid_scheduler_policy_key@Concurrency@@QEAA@PEBD@Z",
        target: "invalid_scheduler_policy_key_ctor_str",
    },
    ExportTarget {
        export: "??0invalid_scheduler_policy_key@Concurrency@@QAA@XZ",
        target: "invalid_scheduler_policy_key_ctor",
    },
    ExportTarget {
        export: "??0invalid_scheduler_policy_key@Concurrency@@QAE@XZ",
        target: "invalid_scheduler_policy_key_ctor",
    },
    ExportTarget {
        export: "??0invalid_scheduler_policy_key@Concurrency@@QEAA@XZ",
        target: "invalid_scheduler_policy_key_ctor",
    },
    ExportTarget {
        export: "??0invalid_scheduler_policy_thread_specification@Concurrency@@QAA@PBD@Z",
        target: "invalid_scheduler_policy_thread_specification_ctor_str",
    },
    ExportTarget {
        export: "??0invalid_scheduler_policy_thread_specification@Concurrency@@QAE@PBD@Z",
        target: "invalid_scheduler_policy_thread_specification_ctor_str",
    },
    ExportTarget {
        export: "??0invalid_scheduler_policy_thread_specification@Concurrency@@QEAA@PEBD@Z",
        target: "invalid_scheduler_policy_thread_specification_ctor_str",
    },
    ExportTarget {
        export: "??0invalid_scheduler_policy_thread_specification@Concurrency@@QAA@XZ",
        target: "invalid_scheduler_policy_thread_specification_ctor",
    },
    ExportTarget {
        export: "??0invalid_scheduler_policy_thread_specification@Concurrency@@QAE@XZ",
        target: "invalid_scheduler_policy_thread_specification_ctor",
    },
    ExportTarget {
        export: "??0invalid_scheduler_policy_thread_specification@Concurrency@@QEAA@XZ",
        target: "invalid_scheduler_policy_thread_specification_ctor",
    },
    ExportTarget {
        export: "??0invalid_scheduler_policy_value@Concurrency@@QAA@PBD@Z",
        target: "invalid_scheduler_policy_value_ctor_str",
    },
    ExportTarget {
        export: "??0invalid_scheduler_policy_value@Concurrency@@QAE@PBD@Z",
        target: "invalid_scheduler_policy_value_ctor_str",
    },
    ExportTarget {
        export: "??0invalid_scheduler_policy_value@Concurrency@@QEAA@PEBD@Z",
        target: "invalid_scheduler_policy_value_ctor_str",
    },
    ExportTarget {
        export: "??0invalid_scheduler_policy_value@Concurrency@@QAA@XZ",
        target: "invalid_scheduler_policy_value_ctor",
    },
    ExportTarget {
        export: "??0invalid_scheduler_policy_value@Concurrency@@QAE@XZ",
        target: "invalid_scheduler_policy_value_ctor",
    },
    ExportTarget {
        export: "??0invalid_scheduler_policy_value@Concurrency@@QEAA@XZ",
        target: "invalid_scheduler_policy_value_ctor",
    },
    ExportTarget {
        export: "??0missing_wait@Concurrency@@QAA@PBD@Z",
        target: "missing_wait_ctor_str",
    },
    ExportTarget {
        export: "??0missing_wait@Concurrency@@QAE@PBD@Z",
        target: "missing_wait_ctor_str",
    },
    ExportTarget {
        export: "??0missing_wait@Concurrency@@QEAA@PEBD@Z",
        target: "missing_wait_ctor_str",
    },
    ExportTarget {
        export: "??0missing_wait@Concurrency@@QAA@XZ",
        target: "missing_wait_ctor",
    },
    ExportTarget {
        export: "??0missing_wait@Concurrency@@QAE@XZ",
        target: "missing_wait_ctor",
    },
    ExportTarget {
        export: "??0missing_wait@Concurrency@@QEAA@XZ",
        target: "missing_wait_ctor",
    },
    ExportTarget {
        export: "??0reader_writer_lock@Concurrency@@QAA@XZ",
        target: "reader_writer_lock_ctor",
    },
    ExportTarget {
        export: "??0reader_writer_lock@Concurrency@@QAE@XZ",
        target: "reader_writer_lock_ctor",
    },
    ExportTarget {
        export: "??0reader_writer_lock@Concurrency@@QEAA@XZ",
        target: "reader_writer_lock_ctor",
    },
    ExportTarget {
        export: "??0scheduler_resource_allocation_error@Concurrency@@QAA@J@Z",
        target: "scheduler_resource_allocation_error_ctor",
    },
    ExportTarget {
        export: "??0scheduler_resource_allocation_error@Concurrency@@QAE@J@Z",
        target: "scheduler_resource_allocation_error_ctor",
    },
    ExportTarget {
        export: "??0scheduler_resource_allocation_error@Concurrency@@QEAA@J@Z",
        target: "scheduler_resource_allocation_error_ctor",
    },
    ExportTarget {
        export: "??0scheduler_resource_allocation_error@Concurrency@@QAA@PBDJ@Z",
        target: "scheduler_resource_allocation_error_ctor_name",
    },
    ExportTarget {
        export: "??0scheduler_resource_allocation_error@Concurrency@@QAE@PBDJ@Z",
        target: "scheduler_resource_allocation_error_ctor_name",
    },
    ExportTarget {
        export: "??0scheduler_resource_allocation_error@Concurrency@@QEAA@PEBDJ@Z",
        target: "scheduler_resource_allocation_error_ctor_name",
    },
    ExportTarget {
        export: "??0scoped_lock@critical_section@Concurrency@@QAA@AAV12@@Z",
        target: "critical_section_scoped_lock_ctor",
    },
    ExportTarget {
        export: "??0scoped_lock@critical_section@Concurrency@@QAE@AAV12@@Z",
        target: "critical_section_scoped_lock_ctor",
    },
    ExportTarget {
        export: "??0scoped_lock@critical_section@Concurrency@@QEAA@AEAV12@@Z",
        target: "critical_section_scoped_lock_ctor",
    },
    ExportTarget {
        export: "??0scoped_lock@reader_writer_lock@Concurrency@@QAA@AAV12@@Z",
        target: "reader_writer_lock_scoped_lock_ctor",
    },
    ExportTarget {
        export: "??0scoped_lock@reader_writer_lock@Concurrency@@QAE@AAV12@@Z",
        target: "reader_writer_lock_scoped_lock_ctor",
    },
    ExportTarget {
        export: "??0scoped_lock@reader_writer_lock@Concurrency@@QEAA@AEAV12@@Z",
        target: "reader_writer_lock_scoped_lock_ctor",
    },
    ExportTarget {
        export: "??0scoped_lock_read@reader_writer_lock@Concurrency@@QAA@AAV12@@Z",
        target: "reader_writer_lock_scoped_lock_read_ctor",
    },
    ExportTarget {
        export: "??0scoped_lock_read@reader_writer_lock@Concurrency@@QAE@AAV12@@Z",
        target: "reader_writer_lock_scoped_lock_read_ctor",
    },
    ExportTarget {
        export: "??0scoped_lock_read@reader_writer_lock@Concurrency@@QEAA@AEAV12@@Z",
        target: "reader_writer_lock_scoped_lock_read_ctor",
    },
    ExportTarget {
        export: "??1SchedulerPolicy@Concurrency@@QAA@XZ",
        target: "SchedulerPolicy_dtor",
    },
    ExportTarget {
        export: "??1SchedulerPolicy@Concurrency@@QAE@XZ",
        target: "SchedulerPolicy_dtor",
    },
    ExportTarget {
        export: "??1SchedulerPolicy@Concurrency@@QEAA@XZ",
        target: "SchedulerPolicy_dtor",
    },
    ExportTarget {
        export: "??1_Cancellation_beacon@details@Concurrency@@QAA@XZ",
        target: "_Cancellation_beacon_dtor",
    },
    ExportTarget {
        export: "??1_Cancellation_beacon@details@Concurrency@@QAE@XZ",
        target: "_Cancellation_beacon_dtor",
    },
    ExportTarget {
        export: "??1_Cancellation_beacon@details@Concurrency@@QEAA@XZ",
        target: "_Cancellation_beacon_dtor",
    },
    ExportTarget {
        export: "??1_Condition_variable@details@Concurrency@@QAA@XZ",
        target: "_Condition_variable_dtor",
    },
    ExportTarget {
        export: "??1_Condition_variable@details@Concurrency@@QAE@XZ",
        target: "_Condition_variable_dtor",
    },
    ExportTarget {
        export: "??1_Condition_variable@details@Concurrency@@QEAA@XZ",
        target: "_Condition_variable_dtor",
    },
    ExportTarget {
        export: "??1_NonReentrantBlockingLock@details@Concurrency@@QAA@XZ",
        target: "_ReentrantBlockingLock_dtor",
    },
    ExportTarget {
        export: "??1_NonReentrantBlockingLock@details@Concurrency@@QAE@XZ",
        target: "_ReentrantBlockingLock_dtor",
    },
    ExportTarget {
        export: "??1_NonReentrantBlockingLock@details@Concurrency@@QEAA@XZ",
        target: "_ReentrantBlockingLock_dtor",
    },
    ExportTarget {
        export: "??1_ReentrantBlockingLock@details@Concurrency@@QAA@XZ",
        target: "_ReentrantBlockingLock_dtor",
    },
    ExportTarget {
        export: "??1_ReentrantBlockingLock@details@Concurrency@@QAE@XZ",
        target: "_ReentrantBlockingLock_dtor",
    },
    ExportTarget {
        export: "??1_ReentrantBlockingLock@details@Concurrency@@QEAA@XZ",
        target: "_ReentrantBlockingLock_dtor",
    },
    ExportTarget {
        export: "??1_Scoped_lock@_NonReentrantPPLLock@details@Concurrency@@QAA@XZ",
        target: "_NonReentrantPPLLock__Scoped_lock_dtor",
    },
    ExportTarget {
        export: "??1_Scoped_lock@_NonReentrantPPLLock@details@Concurrency@@QAE@XZ",
        target: "_NonReentrantPPLLock__Scoped_lock_dtor",
    },
    ExportTarget {
        export: "??1_Scoped_lock@_NonReentrantPPLLock@details@Concurrency@@QEAA@XZ",
        target: "_NonReentrantPPLLock__Scoped_lock_dtor",
    },
    ExportTarget {
        export: "??1_Scoped_lock@_ReentrantPPLLock@details@Concurrency@@QAA@XZ",
        target: "_ReentrantPPLLock__Scoped_lock_dtor",
    },
    ExportTarget {
        export: "??1_Scoped_lock@_ReentrantPPLLock@details@Concurrency@@QAE@XZ",
        target: "_ReentrantPPLLock__Scoped_lock_dtor",
    },
    ExportTarget {
        export: "??1_Scoped_lock@_ReentrantPPLLock@details@Concurrency@@QEAA@XZ",
        target: "_ReentrantPPLLock__Scoped_lock_dtor",
    },
    ExportTarget {
        export: "??1_StructuredTaskCollection@details@Concurrency@@QAA@XZ",
        target: "_StructuredTaskCollection_dtor",
    },
    ExportTarget {
        export: "??1_StructuredTaskCollection@details@Concurrency@@QAE@XZ",
        target: "_StructuredTaskCollection_dtor",
    },
    ExportTarget {
        export: "??1_StructuredTaskCollection@details@Concurrency@@QEAA@XZ",
        target: "_StructuredTaskCollection_dtor",
    },
    ExportTarget {
        export: "??1_Timer@details@Concurrency@@MAA@XZ",
        target: "_Timer_dtor",
    },
    ExportTarget {
        export: "??1_Timer@details@Concurrency@@MAE@XZ",
        target: "_Timer_dtor",
    },
    ExportTarget {
        export: "??1_Timer@details@Concurrency@@MEAA@XZ",
        target: "_Timer_dtor",
    },
    ExportTarget {
        export: "??1__non_rtti_object@std@@UAA@XZ",
        target: "__non_rtti_object_dtor",
    },
    ExportTarget {
        export: "??1__non_rtti_object@std@@UAE@XZ",
        target: "__non_rtti_object_dtor",
    },
    ExportTarget {
        export: "??1__non_rtti_object@std@@UEAA@XZ",
        target: "__non_rtti_object_dtor",
    },
    ExportTarget {
        export: "??1bad_cast@std@@UAA@XZ",
        target: "bad_cast_dtor",
    },
    ExportTarget {
        export: "??1bad_cast@std@@UAE@XZ",
        target: "bad_cast_dtor",
    },
    ExportTarget {
        export: "??1bad_cast@std@@UEAA@XZ",
        target: "bad_cast_dtor",
    },
    ExportTarget {
        export: "??1bad_typeid@std@@UAA@XZ",
        target: "bad_typeid_dtor",
    },
    ExportTarget {
        export: "??1bad_typeid@std@@UAE@XZ",
        target: "bad_typeid_dtor",
    },
    ExportTarget {
        export: "??1bad_typeid@std@@UEAA@XZ",
        target: "bad_typeid_dtor",
    },
    ExportTarget {
        export: "??1critical_section@Concurrency@@QAA@XZ",
        target: "critical_section_dtor",
    },
    ExportTarget {
        export: "??1critical_section@Concurrency@@QAE@XZ",
        target: "critical_section_dtor",
    },
    ExportTarget {
        export: "??1critical_section@Concurrency@@QEAA@XZ",
        target: "critical_section_dtor",
    },
    ExportTarget {
        export: "??1event@Concurrency@@QAA@XZ",
        target: "event_dtor",
    },
    ExportTarget {
        export: "??1event@Concurrency@@QAE@XZ",
        target: "event_dtor",
    },
    ExportTarget {
        export: "??1event@Concurrency@@QEAA@XZ",
        target: "event_dtor",
    },
    ExportTarget {
        export: "??1exception@std@@UAA@XZ",
        target: "exception_dtor",
    },
    ExportTarget {
        export: "??1exception@std@@UAE@XZ",
        target: "exception_dtor",
    },
    ExportTarget {
        export: "??1exception@std@@UEAA@XZ",
        target: "exception_dtor",
    },
    ExportTarget {
        export: "??1reader_writer_lock@Concurrency@@QAA@XZ",
        target: "reader_writer_lock_dtor",
    },
    ExportTarget {
        export: "??1reader_writer_lock@Concurrency@@QAE@XZ",
        target: "reader_writer_lock_dtor",
    },
    ExportTarget {
        export: "??1reader_writer_lock@Concurrency@@QEAA@XZ",
        target: "reader_writer_lock_dtor",
    },
    ExportTarget {
        export: "??1scoped_lock@critical_section@Concurrency@@QAA@XZ",
        target: "critical_section_scoped_lock_dtor",
    },
    ExportTarget {
        export: "??1scoped_lock@critical_section@Concurrency@@QAE@XZ",
        target: "critical_section_scoped_lock_dtor",
    },
    ExportTarget {
        export: "??1scoped_lock@critical_section@Concurrency@@QEAA@XZ",
        target: "critical_section_scoped_lock_dtor",
    },
    ExportTarget {
        export: "??1scoped_lock@reader_writer_lock@Concurrency@@QAA@XZ",
        target: "reader_writer_lock_scoped_lock_dtor",
    },
    ExportTarget {
        export: "??1scoped_lock@reader_writer_lock@Concurrency@@QAE@XZ",
        target: "reader_writer_lock_scoped_lock_dtor",
    },
    ExportTarget {
        export: "??1scoped_lock@reader_writer_lock@Concurrency@@QEAA@XZ",
        target: "reader_writer_lock_scoped_lock_dtor",
    },
    ExportTarget {
        export: "??1scoped_lock_read@reader_writer_lock@Concurrency@@QAA@XZ",
        target: "reader_writer_lock_scoped_lock_read_dtor",
    },
    ExportTarget {
        export: "??1scoped_lock_read@reader_writer_lock@Concurrency@@QAE@XZ",
        target: "reader_writer_lock_scoped_lock_read_dtor",
    },
    ExportTarget {
        export: "??1scoped_lock_read@reader_writer_lock@Concurrency@@QEAA@XZ",
        target: "reader_writer_lock_scoped_lock_read_dtor",
    },
    ExportTarget {
        export: "??1type_info@@UAA@XZ",
        target: "type_info_dtor",
    },
    ExportTarget {
        export: "??1type_info@@UAE@XZ",
        target: "type_info_dtor",
    },
    ExportTarget {
        export: "??1type_info@@UEAA@XZ",
        target: "type_info_dtor",
    },
    ExportTarget {
        export: "??2@YAPAXI@Z",
        target: "operator_new",
    },
    ExportTarget {
        export: "??2@YAPEAX_K@Z",
        target: "operator_new",
    },
    ExportTarget {
        export: "??2@YAPAXIHPBDH@Z",
        target: "operator_new_dbg",
    },
    ExportTarget {
        export: "??2@YAPEAX_KHPEBDH@Z",
        target: "operator_new_dbg",
    },
    ExportTarget {
        export: "??3@YAXPAX@Z",
        target: "operator_delete",
    },
    ExportTarget {
        export: "??3@YAXPEAX@Z",
        target: "operator_delete",
    },
    ExportTarget {
        export: "??4SchedulerPolicy@Concurrency@@QAAAAV01@ABV01@@Z",
        target: "SchedulerPolicy_op_assign",
    },
    ExportTarget {
        export: "??4SchedulerPolicy@Concurrency@@QAEAAV01@ABV01@@Z",
        target: "SchedulerPolicy_op_assign",
    },
    ExportTarget {
        export: "??4SchedulerPolicy@Concurrency@@QEAAAEAV01@AEBV01@@Z",
        target: "SchedulerPolicy_op_assign",
    },
    ExportTarget {
        export: "??4__non_rtti_object@std@@QAAAAV01@ABV01@@Z",
        target: "__non_rtti_object_opequals",
    },
    ExportTarget {
        export: "??4__non_rtti_object@std@@QAEAAV01@ABV01@@Z",
        target: "__non_rtti_object_opequals",
    },
    ExportTarget {
        export: "??4__non_rtti_object@std@@QEAAAEAV01@AEBV01@@Z",
        target: "__non_rtti_object_opequals",
    },
    ExportTarget {
        export: "??4bad_cast@std@@QAAAAV01@ABV01@@Z",
        target: "bad_cast_opequals",
    },
    ExportTarget {
        export: "??4bad_cast@std@@QAEAAV01@ABV01@@Z",
        target: "bad_cast_opequals",
    },
    ExportTarget {
        export: "??4bad_cast@std@@QEAAAEAV01@AEBV01@@Z",
        target: "bad_cast_opequals",
    },
    ExportTarget {
        export: "??4bad_typeid@std@@QAAAAV01@ABV01@@Z",
        target: "bad_typeid_opequals",
    },
    ExportTarget {
        export: "??4bad_typeid@std@@QAEAAV01@ABV01@@Z",
        target: "bad_typeid_opequals",
    },
    ExportTarget {
        export: "??4bad_typeid@std@@QEAAAEAV01@AEBV01@@Z",
        target: "bad_typeid_opequals",
    },
    ExportTarget {
        export: "??4exception@std@@QAAAAV01@ABV01@@Z",
        target: "exception_opequals",
    },
    ExportTarget {
        export: "??4exception@std@@QAEAAV01@ABV01@@Z",
        target: "exception_opequals",
    },
    ExportTarget {
        export: "??4exception@std@@QEAAAEAV01@AEBV01@@Z",
        target: "exception_opequals",
    },
    ExportTarget {
        export: "??8type_info@@QBA_NABV0@@Z",
        target: "type_info_opequals_equals",
    },
    ExportTarget {
        export: "??8type_info@@QBE_NABV0@@Z",
        target: "type_info_opequals_equals",
    },
    ExportTarget {
        export: "??8type_info@@QEBA_NAEBV0@@Z",
        target: "type_info_opequals_equals",
    },
    ExportTarget {
        export: "??9type_info@@QBA_NABV0@@Z",
        target: "type_info_opnot_equals",
    },
    ExportTarget {
        export: "??9type_info@@QBE_NABV0@@Z",
        target: "type_info_opnot_equals",
    },
    ExportTarget {
        export: "??9type_info@@QEBA_NAEBV0@@Z",
        target: "type_info_opnot_equals",
    },
    ExportTarget {
        export: "??_7__non_rtti_object@std@@6B@",
        target: "__non_rtti_object_vtable",
    },
    ExportTarget {
        export: "??_7bad_cast@std@@6B@",
        target: "bad_cast_vtable",
    },
    ExportTarget {
        export: "??_7bad_typeid@std@@6B@",
        target: "bad_typeid_vtable",
    },
    ExportTarget {
        export: "??_7exception@std@@6B@",
        target: "exception_vtable",
    },
    ExportTarget {
        export: "??_F?$_SpinWait@$00@details@Concurrency@@QAAXXZ",
        target: "SpinWait_dtor",
    },
    ExportTarget {
        export: "??_F?$_SpinWait@$00@details@Concurrency@@QAEXXZ",
        target: "SpinWait_dtor",
    },
    ExportTarget {
        export: "??_F?$_SpinWait@$00@details@Concurrency@@QEAAXXZ",
        target: "SpinWait_dtor",
    },
    ExportTarget {
        export: "??_F?$_SpinWait@$0A@@details@Concurrency@@QAAXXZ",
        target: "SpinWait_dtor",
    },
    ExportTarget {
        export: "??_F?$_SpinWait@$0A@@details@Concurrency@@QAEXXZ",
        target: "SpinWait_dtor",
    },
    ExportTarget {
        export: "??_F?$_SpinWait@$0A@@details@Concurrency@@QEAAXXZ",
        target: "SpinWait_dtor",
    },
    ExportTarget {
        export: "??_F_Scheduler@details@Concurrency@@QAAXXZ",
        target: "_Scheduler_ctor",
    },
    ExportTarget {
        export: "??_F_Scheduler@details@Concurrency@@QAEXXZ",
        target: "_Scheduler_ctor",
    },
    ExportTarget {
        export: "??_F_Scheduler@details@Concurrency@@QEAAXXZ",
        target: "_Scheduler_ctor",
    },
    ExportTarget {
        export: "??_Fbad_cast@std@@QAAXXZ",
        target: "bad_cast_default_ctor",
    },
    ExportTarget {
        export: "??_Fbad_cast@std@@QAEXXZ",
        target: "bad_cast_default_ctor",
    },
    ExportTarget {
        export: "??_Fbad_cast@std@@QEAAXXZ",
        target: "bad_cast_default_ctor",
    },
    ExportTarget {
        export: "??_Fbad_typeid@std@@QAAXXZ",
        target: "bad_typeid_default_ctor",
    },
    ExportTarget {
        export: "??_Fbad_typeid@std@@QAEXXZ",
        target: "bad_typeid_default_ctor",
    },
    ExportTarget {
        export: "??_Fbad_typeid@std@@QEAAXXZ",
        target: "bad_typeid_default_ctor",
    },
    ExportTarget {
        export: "??_U@YAPAXI@Z",
        target: "operator_new",
    },
    ExportTarget {
        export: "??_U@YAPEAX_K@Z",
        target: "operator_new",
    },
    ExportTarget {
        export: "??_U@YAPAXIHPBDH@Z",
        target: "operator_new_dbg",
    },
    ExportTarget {
        export: "??_U@YAPEAX_KHPEBDH@Z",
        target: "operator_new_dbg",
    },
    ExportTarget {
        export: "??_V@YAXPAX@Z",
        target: "operator_delete",
    },
    ExportTarget {
        export: "??_V@YAXPEAX@Z",
        target: "operator_delete",
    },
    ExportTarget {
        export: "?Alloc@Concurrency@@YAPAXI@Z",
        target: "Concurrency_Alloc",
    },
    ExportTarget {
        export: "?Alloc@Concurrency@@YAPEAX_K@Z",
        target: "Concurrency_Alloc",
    },
    ExportTarget {
        export: "?Block@Context@Concurrency@@SAXXZ",
        target: "Context_Block",
    },
    ExportTarget {
        export: "?Create@CurrentScheduler@Concurrency@@SAXABVSchedulerPolicy@2@@Z",
        target: "CurrentScheduler_Create",
    },
    ExportTarget {
        export: "?Create@CurrentScheduler@Concurrency@@SAXAEBVSchedulerPolicy@2@@Z",
        target: "CurrentScheduler_Create",
    },
    ExportTarget {
        export: "?Create@Scheduler@Concurrency@@SAPAV12@ABVSchedulerPolicy@2@@Z",
        target: "Scheduler_Create",
    },
    ExportTarget {
        export: "?Create@Scheduler@Concurrency@@SAPEAV12@AEBVSchedulerPolicy@2@@Z",
        target: "Scheduler_Create",
    },
    ExportTarget {
        export: "?CreateScheduleGroup@CurrentScheduler@Concurrency@@SAPAVScheduleGroup@2@AAVlocation@2@@Z",
        target: "CurrentScheduler_CreateScheduleGroup_loc",
    },
    ExportTarget {
        export: "?CreateScheduleGroup@CurrentScheduler@Concurrency@@SAPEAVScheduleGroup@2@AEAVlocation@2@@Z",
        target: "CurrentScheduler_CreateScheduleGroup_loc",
    },
    ExportTarget {
        export: "?CreateScheduleGroup@CurrentScheduler@Concurrency@@SAPAVScheduleGroup@2@XZ",
        target: "CurrentScheduler_CreateScheduleGroup",
    },
    ExportTarget {
        export: "?CreateScheduleGroup@CurrentScheduler@Concurrency@@SAPEAVScheduleGroup@2@XZ",
        target: "CurrentScheduler_CreateScheduleGroup",
    },
    ExportTarget {
        export: "?CurrentContext@Context@Concurrency@@SAPAV12@XZ",
        target: "Context_CurrentContext",
    },
    ExportTarget {
        export: "?CurrentContext@Context@Concurrency@@SAPEAV12@XZ",
        target: "Context_CurrentContext",
    },
    ExportTarget {
        export: "?Detach@CurrentScheduler@Concurrency@@SAXXZ",
        target: "CurrentScheduler_Detach",
    },
    ExportTarget {
        export: "?Free@Concurrency@@YAXPAX@Z",
        target: "Concurrency_Free",
    },
    ExportTarget {
        export: "?Free@Concurrency@@YAXPEAX@Z",
        target: "Concurrency_Free",
    },
    ExportTarget {
        export: "?Get@CurrentScheduler@Concurrency@@SAPAVScheduler@2@XZ",
        target: "CurrentScheduler_Get",
    },
    ExportTarget {
        export: "?Get@CurrentScheduler@Concurrency@@SAPEAVScheduler@2@XZ",
        target: "CurrentScheduler_Get",
    },
    ExportTarget {
        export: "?GetCurrentThreadId@platform@details@Concurrency@@YAJXZ",
        target: "kernel32.GetCurrentThreadId",
    },
    ExportTarget {
        export: "?GetNumberOfVirtualProcessors@CurrentScheduler@Concurrency@@SAIXZ",
        target: "CurrentScheduler_GetNumberOfVirtualProcessors",
    },
    ExportTarget {
        export: "?GetPolicy@CurrentScheduler@Concurrency@@SA?AVSchedulerPolicy@2@XZ",
        target: "CurrentScheduler_GetPolicy",
    },
    ExportTarget {
        export: "?GetPolicyValue@SchedulerPolicy@Concurrency@@QBAIW4PolicyElementKey@2@@Z",
        target: "SchedulerPolicy_GetPolicyValue",
    },
    ExportTarget {
        export: "?GetPolicyValue@SchedulerPolicy@Concurrency@@QBEIW4PolicyElementKey@2@@Z",
        target: "SchedulerPolicy_GetPolicyValue",
    },
    ExportTarget {
        export: "?GetPolicyValue@SchedulerPolicy@Concurrency@@QEBAIW4PolicyElementKey@2@@Z",
        target: "SchedulerPolicy_GetPolicyValue",
    },
    ExportTarget {
        export: "?Id@Context@Concurrency@@SAIXZ",
        target: "Context_Id",
    },
    ExportTarget {
        export: "?Id@CurrentScheduler@Concurrency@@SAIXZ",
        target: "CurrentScheduler_Id",
    },
    ExportTarget {
        export: "?IsAvailableLocation@CurrentScheduler@Concurrency@@SA_NABVlocation@2@@Z",
        target: "CurrentScheduler_IsAvailableLocation",
    },
    ExportTarget {
        export: "?IsAvailableLocation@CurrentScheduler@Concurrency@@SA_NAEBVlocation@2@@Z",
        target: "CurrentScheduler_IsAvailableLocation",
    },
    ExportTarget {
        export: "?IsCurrentTaskCollectionCanceling@Context@Concurrency@@SA_NXZ",
        target: "Context_IsCurrentTaskCollectionCanceling",
    },
    ExportTarget {
        export: "?Oversubscribe@Context@Concurrency@@SAX_N@Z",
        target: "Context_Oversubscribe",
    },
    ExportTarget {
        export: "?RegisterShutdownEvent@CurrentScheduler@Concurrency@@SAXPAX@Z",
        target: "CurrentScheduler_RegisterShutdownEvent",
    },
    ExportTarget {
        export: "?RegisterShutdownEvent@CurrentScheduler@Concurrency@@SAXPEAX@Z",
        target: "CurrentScheduler_RegisterShutdownEvent",
    },
    ExportTarget {
        export: "?ResetDefaultSchedulerPolicy@Scheduler@Concurrency@@SAXXZ",
        target: "Scheduler_ResetDefaultSchedulerPolicy",
    },
    ExportTarget {
        export: "?ScheduleGroupId@Context@Concurrency@@SAIXZ",
        target: "Context_ScheduleGroupId",
    },
    ExportTarget {
        export: "?ScheduleTask@CurrentScheduler@Concurrency@@SAXP6AXPAX@Z0@Z",
        target: "CurrentScheduler_ScheduleTask",
    },
    ExportTarget {
        export: "?ScheduleTask@CurrentScheduler@Concurrency@@SAXP6AXPEAX@Z0@Z",
        target: "CurrentScheduler_ScheduleTask",
    },
    ExportTarget {
        export: "?ScheduleTask@CurrentScheduler@Concurrency@@SAXP6AXPAX@Z0AAVlocation@2@@Z",
        target: "CurrentScheduler_ScheduleTask_loc",
    },
    ExportTarget {
        export: "?ScheduleTask@CurrentScheduler@Concurrency@@SAXP6AXPEAX@Z0AEAVlocation@2@@Z",
        target: "CurrentScheduler_ScheduleTask_loc",
    },
    ExportTarget {
        export: "?SetConcurrencyLimits@SchedulerPolicy@Concurrency@@QAAXII@Z",
        target: "SchedulerPolicy_SetConcurrencyLimits",
    },
    ExportTarget {
        export: "?SetConcurrencyLimits@SchedulerPolicy@Concurrency@@QAEXII@Z",
        target: "SchedulerPolicy_SetConcurrencyLimits",
    },
    ExportTarget {
        export: "?SetConcurrencyLimits@SchedulerPolicy@Concurrency@@QEAAXII@Z",
        target: "SchedulerPolicy_SetConcurrencyLimits",
    },
    ExportTarget {
        export: "?SetDefaultSchedulerPolicy@Scheduler@Concurrency@@SAXABVSchedulerPolicy@2@@Z",
        target: "Scheduler_SetDefaultSchedulerPolicy",
    },
    ExportTarget {
        export: "?SetDefaultSchedulerPolicy@Scheduler@Concurrency@@SAXAEBVSchedulerPolicy@2@@Z",
        target: "Scheduler_SetDefaultSchedulerPolicy",
    },
    ExportTarget {
        export: "?SetPolicyValue@SchedulerPolicy@Concurrency@@QAAIW4PolicyElementKey@2@I@Z",
        target: "SchedulerPolicy_SetPolicyValue",
    },
    ExportTarget {
        export: "?SetPolicyValue@SchedulerPolicy@Concurrency@@QAEIW4PolicyElementKey@2@I@Z",
        target: "SchedulerPolicy_SetPolicyValue",
    },
    ExportTarget {
        export: "?SetPolicyValue@SchedulerPolicy@Concurrency@@QEAAIW4PolicyElementKey@2@I@Z",
        target: "SchedulerPolicy_SetPolicyValue",
    },
    ExportTarget {
        export: "?VirtualProcessorId@Context@Concurrency@@SAIXZ",
        target: "Context_VirtualProcessorId",
    },
    ExportTarget {
        export: "?Yield@Context@Concurrency@@SAXXZ",
        target: "Context_Yield",
    },
    ExportTarget {
        export: "?_Acquire@_NonReentrantBlockingLock@details@Concurrency@@QAAXXZ",
        target: "_ReentrantBlockingLock__Acquire",
    },
    ExportTarget {
        export: "?_Acquire@_NonReentrantBlockingLock@details@Concurrency@@QAEXXZ",
        target: "_ReentrantBlockingLock__Acquire",
    },
    ExportTarget {
        export: "?_Acquire@_NonReentrantBlockingLock@details@Concurrency@@QEAAXXZ",
        target: "_ReentrantBlockingLock__Acquire",
    },
    ExportTarget {
        export: "?_Acquire@_NonReentrantPPLLock@details@Concurrency@@QAAXPAX@Z",
        target: "_NonReentrantPPLLock__Acquire",
    },
    ExportTarget {
        export: "?_Acquire@_NonReentrantPPLLock@details@Concurrency@@QAEXPAX@Z",
        target: "_NonReentrantPPLLock__Acquire",
    },
    ExportTarget {
        export: "?_Acquire@_NonReentrantPPLLock@details@Concurrency@@QEAAXPEAX@Z",
        target: "_NonReentrantPPLLock__Acquire",
    },
    ExportTarget {
        export: "?_Acquire@_ReentrantBlockingLock@details@Concurrency@@QAAXXZ",
        target: "_ReentrantBlockingLock__Acquire",
    },
    ExportTarget {
        export: "?_Acquire@_ReentrantBlockingLock@details@Concurrency@@QAEXXZ",
        target: "_ReentrantBlockingLock__Acquire",
    },
    ExportTarget {
        export: "?_Acquire@_ReentrantBlockingLock@details@Concurrency@@QEAAXXZ",
        target: "_ReentrantBlockingLock__Acquire",
    },
    ExportTarget {
        export: "?_Acquire@_ReentrantPPLLock@details@Concurrency@@QAAXPAX@Z",
        target: "_ReentrantPPLLock__Acquire",
    },
    ExportTarget {
        export: "?_Acquire@_ReentrantPPLLock@details@Concurrency@@QAEXPAX@Z",
        target: "_ReentrantPPLLock__Acquire",
    },
    ExportTarget {
        export: "?_Acquire@_ReentrantPPLLock@details@Concurrency@@QEAAXPEAX@Z",
        target: "_ReentrantPPLLock__Acquire",
    },
    ExportTarget {
        export: "?_Cancel@_StructuredTaskCollection@details@Concurrency@@QAAXXZ",
        target: "_StructuredTaskCollection__Cancel",
    },
    ExportTarget {
        export: "?_Cancel@_StructuredTaskCollection@details@Concurrency@@QAEXXZ",
        target: "_StructuredTaskCollection__Cancel",
    },
    ExportTarget {
        export: "?_Cancel@_StructuredTaskCollection@details@Concurrency@@QEAAXXZ",
        target: "_StructuredTaskCollection__Cancel",
    },
    ExportTarget {
        export: "?_CheckTaskCollection@_UnrealizedChore@details@Concurrency@@IAAXXZ",
        target: "_UnrealizedChore__CheckTaskCollection",
    },
    ExportTarget {
        export: "?_CheckTaskCollection@_UnrealizedChore@details@Concurrency@@IAEXXZ",
        target: "_UnrealizedChore__CheckTaskCollection",
    },
    ExportTarget {
        export: "?_CheckTaskCollection@_UnrealizedChore@details@Concurrency@@IEAAXXZ",
        target: "_UnrealizedChore__CheckTaskCollection",
    },
    ExportTarget {
        export: "?_Confirm_cancel@_Cancellation_beacon@details@Concurrency@@QAA_NXZ",
        target: "_Cancellation_beacon__Confirm_cancel",
    },
    ExportTarget {
        export: "?_Confirm_cancel@_Cancellation_beacon@details@Concurrency@@QAE_NXZ",
        target: "_Cancellation_beacon__Confirm_cancel",
    },
    ExportTarget {
        export: "?_Confirm_cancel@_Cancellation_beacon@details@Concurrency@@QEAA_NXZ",
        target: "_Cancellation_beacon__Confirm_cancel",
    },
    ExportTarget {
        export: "?_CurrentContext@_Context@details@Concurrency@@SA?AV123@XZ",
        target: "_Context__CurrentContext",
    },
    ExportTarget {
        export: "?_DoYield@?$_SpinWait@$00@details@Concurrency@@IAAXXZ",
        target: "SpinWait__DoYield",
    },
    ExportTarget {
        export: "?_DoYield@?$_SpinWait@$00@details@Concurrency@@IAEXXZ",
        target: "SpinWait__DoYield",
    },
    ExportTarget {
        export: "?_DoYield@?$_SpinWait@$00@details@Concurrency@@IEAAXXZ",
        target: "SpinWait__DoYield",
    },
    ExportTarget {
        export: "?_DoYield@?$_SpinWait@$0A@@details@Concurrency@@IAAXXZ",
        target: "SpinWait__DoYield",
    },
    ExportTarget {
        export: "?_DoYield@?$_SpinWait@$0A@@details@Concurrency@@IAEXXZ",
        target: "SpinWait__DoYield",
    },
    ExportTarget {
        export: "?_DoYield@?$_SpinWait@$0A@@details@Concurrency@@IEAAXXZ",
        target: "SpinWait__DoYield",
    },
    ExportTarget {
        export: "?_Get@_CurrentScheduler@details@Concurrency@@SA?AV_Scheduler@23@XZ",
        target: "_CurrentScheduler__Get",
    },
    ExportTarget {
        export: "?_GetConcurrency@details@Concurrency@@YAIXZ",
        target: "_GetConcurrency",
    },
    ExportTarget {
        export: "?_GetNumberOfVirtualProcessors@_CurrentScheduler@details@Concurrency@@SAIXZ",
        target: "_CurrentScheduler__GetNumberOfVirtualProcessors",
    },
    ExportTarget {
        export: "?_GetScheduler@_Scheduler@details@Concurrency@@QAAPAVScheduler@3@XZ",
        target: "_Scheduler__GetScheduler",
    },
    ExportTarget {
        export: "?_GetScheduler@_Scheduler@details@Concurrency@@QAEPAVScheduler@3@XZ",
        target: "_Scheduler__GetScheduler",
    },
    ExportTarget {
        export: "?_GetScheduler@_Scheduler@details@Concurrency@@QEAAPEAVScheduler@3@XZ",
        target: "_Scheduler__GetScheduler",
    },
    ExportTarget {
        export: "?_Id@_CurrentScheduler@details@Concurrency@@SAIXZ",
        target: "_CurrentScheduler__Id",
    },
    ExportTarget {
        export: "?_IsCanceling@_StructuredTaskCollection@details@Concurrency@@QAA_NXZ",
        target: "_StructuredTaskCollection__IsCanceling",
    },
    ExportTarget {
        export: "?_IsCanceling@_StructuredTaskCollection@details@Concurrency@@QAE_NXZ",
        target: "_StructuredTaskCollection__IsCanceling",
    },
    ExportTarget {
        export: "?_IsCanceling@_StructuredTaskCollection@details@Concurrency@@QEAA_NXZ",
        target: "_StructuredTaskCollection__IsCanceling",
    },
    ExportTarget {
        export: "?_IsSynchronouslyBlocked@_Context@details@Concurrency@@QBA_NXZ",
        target: "_Context_IsSynchronouslyBlocked",
    },
    ExportTarget {
        export: "?_IsSynchronouslyBlocked@_Context@details@Concurrency@@QBE_NXZ",
        target: "_Context_IsSynchronouslyBlocked",
    },
    ExportTarget {
        export: "?_IsSynchronouslyBlocked@_Context@details@Concurrency@@QEBA_NXZ",
        target: "_Context_IsSynchronouslyBlocked",
    },
    ExportTarget {
        export: "?_NumberOfSpins@?$_SpinWait@$00@details@Concurrency@@IAAKXZ",
        target: "SpinWait__NumberOfSpins",
    },
    ExportTarget {
        export: "?_NumberOfSpins@?$_SpinWait@$00@details@Concurrency@@IAEKXZ",
        target: "SpinWait__NumberOfSpins",
    },
    ExportTarget {
        export: "?_NumberOfSpins@?$_SpinWait@$00@details@Concurrency@@IEAAKXZ",
        target: "SpinWait__NumberOfSpins",
    },
    ExportTarget {
        export: "?_NumberOfSpins@?$_SpinWait@$0A@@details@Concurrency@@IAAKXZ",
        target: "SpinWait__NumberOfSpins",
    },
    ExportTarget {
        export: "?_NumberOfSpins@?$_SpinWait@$0A@@details@Concurrency@@IAEKXZ",
        target: "SpinWait__NumberOfSpins",
    },
    ExportTarget {
        export: "?_NumberOfSpins@?$_SpinWait@$0A@@details@Concurrency@@IEAAKXZ",
        target: "SpinWait__NumberOfSpins",
    },
    ExportTarget {
        export: "?_Reference@_Scheduler@details@Concurrency@@QAAIXZ",
        target: "_Scheduler__Reference",
    },
    ExportTarget {
        export: "?_Reference@_Scheduler@details@Concurrency@@QAEIXZ",
        target: "_Scheduler__Reference",
    },
    ExportTarget {
        export: "?_Reference@_Scheduler@details@Concurrency@@QEAAIXZ",
        target: "_Scheduler__Reference",
    },
    ExportTarget {
        export: "?_Release@_NonReentrantBlockingLock@details@Concurrency@@QAAXXZ",
        target: "_ReentrantBlockingLock__Release",
    },
    ExportTarget {
        export: "?_Release@_NonReentrantBlockingLock@details@Concurrency@@QAEXXZ",
        target: "_ReentrantBlockingLock__Release",
    },
    ExportTarget {
        export: "?_Release@_NonReentrantBlockingLock@details@Concurrency@@QEAAXXZ",
        target: "_ReentrantBlockingLock__Release",
    },
    ExportTarget {
        export: "?_Release@_NonReentrantPPLLock@details@Concurrency@@QAAXXZ",
        target: "_NonReentrantPPLLock__Release",
    },
    ExportTarget {
        export: "?_Release@_NonReentrantPPLLock@details@Concurrency@@QAEXXZ",
        target: "_NonReentrantPPLLock__Release",
    },
    ExportTarget {
        export: "?_Release@_NonReentrantPPLLock@details@Concurrency@@QEAAXXZ",
        target: "_NonReentrantPPLLock__Release",
    },
    ExportTarget {
        export: "?_Release@_ReentrantBlockingLock@details@Concurrency@@QAAXXZ",
        target: "_ReentrantBlockingLock__Release",
    },
    ExportTarget {
        export: "?_Release@_ReentrantBlockingLock@details@Concurrency@@QAEXXZ",
        target: "_ReentrantBlockingLock__Release",
    },
    ExportTarget {
        export: "?_Release@_ReentrantBlockingLock@details@Concurrency@@QEAAXXZ",
        target: "_ReentrantBlockingLock__Release",
    },
    ExportTarget {
        export: "?_Release@_ReentrantPPLLock@details@Concurrency@@QAAXXZ",
        target: "_ReentrantPPLLock__Release",
    },
    ExportTarget {
        export: "?_Release@_ReentrantPPLLock@details@Concurrency@@QAEXXZ",
        target: "_ReentrantPPLLock__Release",
    },
    ExportTarget {
        export: "?_Release@_ReentrantPPLLock@details@Concurrency@@QEAAXXZ",
        target: "_ReentrantPPLLock__Release",
    },
    ExportTarget {
        export: "?_Release@_Scheduler@details@Concurrency@@QAAIXZ",
        target: "_Scheduler__Release",
    },
    ExportTarget {
        export: "?_Release@_Scheduler@details@Concurrency@@QAEIXZ",
        target: "_Scheduler__Release",
    },
    ExportTarget {
        export: "?_Release@_Scheduler@details@Concurrency@@QEAAIXZ",
        target: "_Scheduler__Release",
    },
    ExportTarget {
        export: "?_Reset@?$_SpinWait@$00@details@Concurrency@@IAAXXZ",
        target: "SpinWait__Reset",
    },
    ExportTarget {
        export: "?_Reset@?$_SpinWait@$00@details@Concurrency@@IAEXXZ",
        target: "SpinWait__Reset",
    },
    ExportTarget {
        export: "?_Reset@?$_SpinWait@$00@details@Concurrency@@IEAAXXZ",
        target: "SpinWait__Reset",
    },
    ExportTarget {
        export: "?_Reset@?$_SpinWait@$0A@@details@Concurrency@@IAAXXZ",
        target: "SpinWait__Reset",
    },
    ExportTarget {
        export: "?_Reset@?$_SpinWait@$0A@@details@Concurrency@@IAEXXZ",
        target: "SpinWait__Reset",
    },
    ExportTarget {
        export: "?_Reset@?$_SpinWait@$0A@@details@Concurrency@@IEAAXXZ",
        target: "SpinWait__Reset",
    },
    ExportTarget {
        export: "?_RunAndWait@_StructuredTaskCollection@details@Concurrency@@QAA?AW4_TaskCollectionStatus@23@PAV_UnrealizedChore@23@@Z",
        target: "_StructuredTaskCollection__RunAndWait",
    },
    ExportTarget {
        export: "?_RunAndWait@_StructuredTaskCollection@details@Concurrency@@QAG?AW4_TaskCollectionStatus@23@PAV_UnrealizedChore@23@@Z",
        target: "_StructuredTaskCollection__RunAndWait",
    },
    ExportTarget {
        export: "?_RunAndWait@_StructuredTaskCollection@details@Concurrency@@QEAA?AW4_TaskCollectionStatus@23@PEAV_UnrealizedChore@23@@Z",
        target: "_StructuredTaskCollection__RunAndWait",
    },
    ExportTarget {
        export: "?_Schedule@_StructuredTaskCollection@details@Concurrency@@QAAXPAV_UnrealizedChore@23@@Z",
        target: "_StructuredTaskCollection__Schedule",
    },
    ExportTarget {
        export: "?_Schedule@_StructuredTaskCollection@details@Concurrency@@QAEXPAV_UnrealizedChore@23@@Z",
        target: "_StructuredTaskCollection__Schedule",
    },
    ExportTarget {
        export: "?_Schedule@_StructuredTaskCollection@details@Concurrency@@QEAAXPEAV_UnrealizedChore@23@@Z",
        target: "_StructuredTaskCollection__Schedule",
    },
    ExportTarget {
        export: "?_Schedule@_StructuredTaskCollection@details@Concurrency@@QAAXPAV_UnrealizedChore@23@PAVlocation@3@@Z",
        target: "_StructuredTaskCollection__Schedule_loc",
    },
    ExportTarget {
        export: "?_Schedule@_StructuredTaskCollection@details@Concurrency@@QAEXPAV_UnrealizedChore@23@PAVlocation@3@@Z",
        target: "_StructuredTaskCollection__Schedule_loc",
    },
    ExportTarget {
        export: "?_Schedule@_StructuredTaskCollection@details@Concurrency@@QEAAXPEAV_UnrealizedChore@23@PEAVlocation@3@@Z",
        target: "_StructuredTaskCollection__Schedule_loc",
    },
    ExportTarget {
        export: "?_ScheduleTask@_CurrentScheduler@details@Concurrency@@SAXP6AXPAX@Z0@Z",
        target: "_CurrentScheduler__ScheduleTask",
    },
    ExportTarget {
        export: "?_ScheduleTask@_CurrentScheduler@details@Concurrency@@SAXP6AXPEAX@Z0@Z",
        target: "_CurrentScheduler__ScheduleTask",
    },
    ExportTarget {
        export: "?_SetSpinCount@?$_SpinWait@$00@details@Concurrency@@QAAXI@Z",
        target: "SpinWait__SetSpinCount",
    },
    ExportTarget {
        export: "?_SetSpinCount@?$_SpinWait@$00@details@Concurrency@@QAEXI@Z",
        target: "SpinWait__SetSpinCount",
    },
    ExportTarget {
        export: "?_SetSpinCount@?$_SpinWait@$00@details@Concurrency@@QEAAXI@Z",
        target: "SpinWait__SetSpinCount",
    },
    ExportTarget {
        export: "?_SetSpinCount@?$_SpinWait@$0A@@details@Concurrency@@QAAXI@Z",
        target: "SpinWait__SetSpinCount",
    },
    ExportTarget {
        export: "?_SetSpinCount@?$_SpinWait@$0A@@details@Concurrency@@QAEXI@Z",
        target: "SpinWait__SetSpinCount",
    },
    ExportTarget {
        export: "?_SetSpinCount@?$_SpinWait@$0A@@details@Concurrency@@QEAAXI@Z",
        target: "SpinWait__SetSpinCount",
    },
    ExportTarget {
        export: "?_ShouldSpinAgain@?$_SpinWait@$00@details@Concurrency@@IAA_NXZ",
        target: "SpinWait__ShouldSpinAgain",
    },
    ExportTarget {
        export: "?_ShouldSpinAgain@?$_SpinWait@$00@details@Concurrency@@IAE_NXZ",
        target: "SpinWait__ShouldSpinAgain",
    },
    ExportTarget {
        export: "?_ShouldSpinAgain@?$_SpinWait@$00@details@Concurrency@@IEAA_NXZ",
        target: "SpinWait__ShouldSpinAgain",
    },
    ExportTarget {
        export: "?_ShouldSpinAgain@?$_SpinWait@$0A@@details@Concurrency@@IAA_NXZ",
        target: "SpinWait__ShouldSpinAgain",
    },
    ExportTarget {
        export: "?_ShouldSpinAgain@?$_SpinWait@$0A@@details@Concurrency@@IAE_NXZ",
        target: "SpinWait__ShouldSpinAgain",
    },
    ExportTarget {
        export: "?_ShouldSpinAgain@?$_SpinWait@$0A@@details@Concurrency@@IEAA_NXZ",
        target: "SpinWait__ShouldSpinAgain",
    },
    ExportTarget {
        export: "?_SpinOnce@?$_SpinWait@$00@details@Concurrency@@QAA_NXZ",
        target: "SpinWait__SpinOnce",
    },
    ExportTarget {
        export: "?_SpinOnce@?$_SpinWait@$00@details@Concurrency@@QAE_NXZ",
        target: "SpinWait__SpinOnce",
    },
    ExportTarget {
        export: "?_SpinOnce@?$_SpinWait@$00@details@Concurrency@@QEAA_NXZ",
        target: "SpinWait__SpinOnce",
    },
    ExportTarget {
        export: "?_SpinOnce@?$_SpinWait@$0A@@details@Concurrency@@QAA_NXZ",
        target: "SpinWait__SpinOnce",
    },
    ExportTarget {
        export: "?_SpinOnce@?$_SpinWait@$0A@@details@Concurrency@@QAE_NXZ",
        target: "SpinWait__SpinOnce",
    },
    ExportTarget {
        export: "?_SpinOnce@?$_SpinWait@$0A@@details@Concurrency@@QEAA_NXZ",
        target: "SpinWait__SpinOnce",
    },
    ExportTarget {
        export: "?_SpinYield@Context@Concurrency@@SAXXZ",
        target: "Context__SpinYield",
    },
    ExportTarget {
        export: "?_Start@_Timer@details@Concurrency@@IAAXXZ",
        target: "_Timer__Start",
    },
    ExportTarget {
        export: "?_Start@_Timer@details@Concurrency@@IAEXXZ",
        target: "_Timer__Start",
    },
    ExportTarget {
        export: "?_Start@_Timer@details@Concurrency@@IEAAXXZ",
        target: "_Timer__Start",
    },
    ExportTarget {
        export: "?_Stop@_Timer@details@Concurrency@@IAAXXZ",
        target: "_Timer__Stop",
    },
    ExportTarget {
        export: "?_Stop@_Timer@details@Concurrency@@IAEXXZ",
        target: "_Timer__Stop",
    },
    ExportTarget {
        export: "?_Stop@_Timer@details@Concurrency@@IEAAXXZ",
        target: "_Timer__Stop",
    },
    ExportTarget {
        export: "?_Trace_agents@Concurrency@@YAXW4Agents_EventType@1@_JZZ",
        target: "_Trace_agents",
    },
    ExportTarget {
        export: "?_Trace_ppl_function@Concurrency@@YAXABU_GUID@@EW4ConcRT_EventType@1@@Z",
        target: "_Trace_ppl_function",
    },
    ExportTarget {
        export: "?_Trace_ppl_function@Concurrency@@YAXAEBU_GUID@@EW4ConcRT_EventType@1@@Z",
        target: "_Trace_ppl_function",
    },
    ExportTarget {
        export: "?_TryAcquire@_NonReentrantBlockingLock@details@Concurrency@@QAA_NXZ",
        target: "_ReentrantBlockingLock__TryAcquire",
    },
    ExportTarget {
        export: "?_TryAcquire@_NonReentrantBlockingLock@details@Concurrency@@QAE_NXZ",
        target: "_ReentrantBlockingLock__TryAcquire",
    },
    ExportTarget {
        export: "?_TryAcquire@_NonReentrantBlockingLock@details@Concurrency@@QEAA_NXZ",
        target: "_ReentrantBlockingLock__TryAcquire",
    },
    ExportTarget {
        export: "?_TryAcquire@_ReentrantBlockingLock@details@Concurrency@@QAA_NXZ",
        target: "_ReentrantBlockingLock__TryAcquire",
    },
    ExportTarget {
        export: "?_TryAcquire@_ReentrantBlockingLock@details@Concurrency@@QAE_NXZ",
        target: "_ReentrantBlockingLock__TryAcquire",
    },
    ExportTarget {
        export: "?_TryAcquire@_ReentrantBlockingLock@details@Concurrency@@QEAA_NXZ",
        target: "_ReentrantBlockingLock__TryAcquire",
    },
    ExportTarget {
        export: "?_Value@_SpinCount@details@Concurrency@@SAIXZ",
        target: "SpinCount__Value",
    },
    ExportTarget {
        export: "?_Yield@_Context@details@Concurrency@@SAXXZ",
        target: "Context_Yield",
    },
    ExportTarget {
        export: "?__ExceptionPtrAssign@@YAXPAXPBX@Z",
        target: "__ExceptionPtrAssign",
    },
    ExportTarget {
        export: "?__ExceptionPtrAssign@@YAXPEAXPEBX@Z",
        target: "__ExceptionPtrAssign",
    },
    ExportTarget {
        export: "?__ExceptionPtrCompare@@YA_NPBX0@Z",
        target: "__ExceptionPtrCompare",
    },
    ExportTarget {
        export: "?__ExceptionPtrCompare@@YA_NPEBX0@Z",
        target: "__ExceptionPtrCompare",
    },
    ExportTarget {
        export: "?__ExceptionPtrCopy@@YAXPAXPBX@Z",
        target: "__ExceptionPtrCopy",
    },
    ExportTarget {
        export: "?__ExceptionPtrCopy@@YAXPEAXPEBX@Z",
        target: "__ExceptionPtrCopy",
    },
    ExportTarget {
        export: "?__ExceptionPtrCopyException@@YAXPAXPBX1@Z",
        target: "__ExceptionPtrCopyException",
    },
    ExportTarget {
        export: "?__ExceptionPtrCopyException@@YAXPEAXPEBX1@Z",
        target: "__ExceptionPtrCopyException",
    },
    ExportTarget {
        export: "?__ExceptionPtrCreate@@YAXPAX@Z",
        target: "__ExceptionPtrCreate",
    },
    ExportTarget {
        export: "?__ExceptionPtrCreate@@YAXPEAX@Z",
        target: "__ExceptionPtrCreate",
    },
    ExportTarget {
        export: "?__ExceptionPtrCurrentException@@YAXPAX@Z",
        target: "__ExceptionPtrCurrentException",
    },
    ExportTarget {
        export: "?__ExceptionPtrCurrentException@@YAXPEAX@Z",
        target: "__ExceptionPtrCurrentException",
    },
    ExportTarget {
        export: "?__ExceptionPtrDestroy@@YAXPAX@Z",
        target: "__ExceptionPtrDestroy",
    },
    ExportTarget {
        export: "?__ExceptionPtrDestroy@@YAXPEAX@Z",
        target: "__ExceptionPtrDestroy",
    },
    ExportTarget {
        export: "?__ExceptionPtrRethrow@@YAXPBX@Z",
        target: "__ExceptionPtrRethrow",
    },
    ExportTarget {
        export: "?__ExceptionPtrRethrow@@YAXPEBX@Z",
        target: "__ExceptionPtrRethrow",
    },
    ExportTarget {
        export: "?__ExceptionPtrSwap@@YAXPAX0@Z",
        target: "__ExceptionPtrSwap",
    },
    ExportTarget {
        export: "?__ExceptionPtrSwap@@YAXPEAX0@Z",
        target: "__ExceptionPtrSwap",
    },
    ExportTarget {
        export: "?__ExceptionPtrToBool@@YA_NPBX@Z",
        target: "__ExceptionPtrToBool",
    },
    ExportTarget {
        export: "?__ExceptionPtrToBool@@YA_NPEBX@Z",
        target: "__ExceptionPtrToBool",
    },
    ExportTarget {
        export: "?_invalid_parameter@@YAXPBG00II@Z",
        target: "_invalid_parameter",
    },
    ExportTarget {
        export: "?_invalid_parameter@@YAXPEBG00I_K@Z",
        target: "_invalid_parameter",
    },
    ExportTarget {
        export: "?_is_exception_typeof@@YAHABVtype_info@@PAU_EXCEPTION_POINTERS@@@Z",
        target: "_is_exception_typeof",
    },
    ExportTarget {
        export: "?_is_exception_typeof@@YAHAEBVtype_info@@PEAU_EXCEPTION_POINTERS@@@Z",
        target: "_is_exception_typeof",
    },
    ExportTarget {
        export: "?_name_internal_method@type_info@@QBAPBDPAU__type_info_node@@@Z",
        target: "type_info_name_internal_method",
    },
    ExportTarget {
        export: "?_name_internal_method@type_info@@QBEPBDPAU__type_info_node@@@Z",
        target: "type_info_name_internal_method",
    },
    ExportTarget {
        export: "?_name_internal_method@type_info@@QEBAPEBDPEAU__type_info_node@@@Z",
        target: "type_info_name_internal_method",
    },
    ExportTarget {
        export: "?_open@@YAHPBDHH@Z",
        target: "_open",
    },
    ExportTarget {
        export: "?_open@@YAHPEBDHH@Z",
        target: "_open",
    },
    ExportTarget {
        export: "?_query_new_handler@@YAP6AHI@ZXZ",
        target: "_query_new_handler",
    },
    ExportTarget {
        export: "?_query_new_handler@@YAP6AH_K@ZXZ",
        target: "_query_new_handler",
    },
    ExportTarget {
        export: "?_query_new_mode@@YAHXZ",
        target: "_query_new_mode",
    },
    ExportTarget {
        export: "?_set_new_handler@@YAP6AHI@ZP6AHI@Z@Z",
        target: "_set_new_handler",
    },
    ExportTarget {
        export: "?_set_new_handler@@YAP6AH_K@ZP6AH0@Z@Z",
        target: "_set_new_handler",
    },
    ExportTarget {
        export: "?_set_new_mode@@YAHH@Z",
        target: "_set_new_mode",
    },
    ExportTarget {
        export: "?_set_se_translator@@YAP6AXIPAU_EXCEPTION_POINTERS@@@ZP6AXI0@Z@Z",
        target: "_set_se_translator",
    },
    ExportTarget {
        export: "?_set_se_translator@@YAP6AXIPEAU_EXCEPTION_POINTERS@@@ZP6AXI0@Z@Z",
        target: "_set_se_translator",
    },
    ExportTarget {
        export: "?_sopen@@YAHPBDHHH@Z",
        target: "_sopen",
    },
    ExportTarget {
        export: "?_sopen@@YAHPEBDHHH@Z",
        target: "_sopen",
    },
    ExportTarget {
        export: "?_wopen@@YAHPB_WHH@Z",
        target: "_wopen",
    },
    ExportTarget {
        export: "?_wopen@@YAHPEB_WHH@Z",
        target: "_wopen",
    },
    ExportTarget {
        export: "?_wsopen@@YAHPB_WHHH@Z",
        target: "_wsopen",
    },
    ExportTarget {
        export: "?_wsopen@@YAHPEB_WHHH@Z",
        target: "_wsopen",
    },
    ExportTarget {
        export: "?before@type_info@@QBA_NABV1@@Z",
        target: "type_info_before",
    },
    ExportTarget {
        export: "?before@type_info@@QBE_NABV1@@Z",
        target: "type_info_before",
    },
    ExportTarget {
        export: "?before@type_info@@QEBA_NAEBV1@@Z",
        target: "type_info_before",
    },
    ExportTarget {
        export: "?get_error_code@scheduler_resource_allocation_error@Concurrency@@QBAJXZ",
        target: "scheduler_resource_allocation_error_get_error_code",
    },
    ExportTarget {
        export: "?get_error_code@scheduler_resource_allocation_error@Concurrency@@QBEJXZ",
        target: "scheduler_resource_allocation_error_get_error_code",
    },
    ExportTarget {
        export: "?get_error_code@scheduler_resource_allocation_error@Concurrency@@QEBAJXZ",
        target: "scheduler_resource_allocation_error_get_error_code",
    },
    ExportTarget {
        export: "?lock@critical_section@Concurrency@@QAAXXZ",
        target: "critical_section_lock",
    },
    ExportTarget {
        export: "?lock@critical_section@Concurrency@@QAEXXZ",
        target: "critical_section_lock",
    },
    ExportTarget {
        export: "?lock@critical_section@Concurrency@@QEAAXXZ",
        target: "critical_section_lock",
    },
    ExportTarget {
        export: "?lock@reader_writer_lock@Concurrency@@QAAXXZ",
        target: "reader_writer_lock_lock",
    },
    ExportTarget {
        export: "?lock@reader_writer_lock@Concurrency@@QAEXXZ",
        target: "reader_writer_lock_lock",
    },
    ExportTarget {
        export: "?lock@reader_writer_lock@Concurrency@@QEAAXXZ",
        target: "reader_writer_lock_lock",
    },
    ExportTarget {
        export: "?lock_read@reader_writer_lock@Concurrency@@QAAXXZ",
        target: "reader_writer_lock_lock_read",
    },
    ExportTarget {
        export: "?lock_read@reader_writer_lock@Concurrency@@QAEXXZ",
        target: "reader_writer_lock_lock_read",
    },
    ExportTarget {
        export: "?lock_read@reader_writer_lock@Concurrency@@QEAAXXZ",
        target: "reader_writer_lock_lock_read",
    },
    ExportTarget {
        export: "?name@type_info@@QBAPBDPAU__type_info_node@@@Z",
        target: "type_info_name_internal_method",
    },
    ExportTarget {
        export: "?name@type_info@@QBEPBDPAU__type_info_node@@@Z",
        target: "type_info_name_internal_method",
    },
    ExportTarget {
        export: "?name@type_info@@QEBAPEBDPEAU__type_info_node@@@Z",
        target: "type_info_name_internal_method",
    },
    ExportTarget {
        export: "?native_handle@critical_section@Concurrency@@QAAAAV12@XZ",
        target: "critical_section_native_handle",
    },
    ExportTarget {
        export: "?native_handle@critical_section@Concurrency@@QAEAAV12@XZ",
        target: "critical_section_native_handle",
    },
    ExportTarget {
        export: "?native_handle@critical_section@Concurrency@@QEAAAEAV12@XZ",
        target: "critical_section_native_handle",
    },
    ExportTarget {
        export: "?notify_all@_Condition_variable@details@Concurrency@@QAAXXZ",
        target: "_Condition_variable_notify_all",
    },
    ExportTarget {
        export: "?notify_all@_Condition_variable@details@Concurrency@@QAEXXZ",
        target: "_Condition_variable_notify_all",
    },
    ExportTarget {
        export: "?notify_all@_Condition_variable@details@Concurrency@@QEAAXXZ",
        target: "_Condition_variable_notify_all",
    },
    ExportTarget {
        export: "?notify_one@_Condition_variable@details@Concurrency@@QAAXXZ",
        target: "_Condition_variable_notify_one",
    },
    ExportTarget {
        export: "?notify_one@_Condition_variable@details@Concurrency@@QAEXXZ",
        target: "_Condition_variable_notify_one",
    },
    ExportTarget {
        export: "?notify_one@_Condition_variable@details@Concurrency@@QEAAXXZ",
        target: "_Condition_variable_notify_one",
    },
    ExportTarget {
        export: "?raw_name@type_info@@QBAPBDXZ",
        target: "type_info_raw_name",
    },
    ExportTarget {
        export: "?raw_name@type_info@@QBEPBDXZ",
        target: "type_info_raw_name",
    },
    ExportTarget {
        export: "?raw_name@type_info@@QEBAPEBDXZ",
        target: "type_info_raw_name",
    },
    ExportTarget {
        export: "?reset@event@Concurrency@@QAAXXZ",
        target: "event_reset",
    },
    ExportTarget {
        export: "?reset@event@Concurrency@@QAEXXZ",
        target: "event_reset",
    },
    ExportTarget {
        export: "?reset@event@Concurrency@@QEAAXXZ",
        target: "event_reset",
    },
    ExportTarget {
        export: "?set@event@Concurrency@@QAAXXZ",
        target: "event_set",
    },
    ExportTarget {
        export: "?set@event@Concurrency@@QAEXXZ",
        target: "event_set",
    },
    ExportTarget {
        export: "?set@event@Concurrency@@QEAAXXZ",
        target: "event_set",
    },
    ExportTarget {
        export: "?set_new_handler@@YAP6AXXZP6AXXZ@Z",
        target: "set_new_handler",
    },
    ExportTarget {
        export: "?set_terminate@@YAP6AXXZP6AXXZ@Z",
        target: "set_terminate",
    },
    ExportTarget {
        export: "?set_unexpected@@YAP6AXXZP6AXXZ@Z",
        target: "set_unexpected",
    },
    ExportTarget {
        export: "?swprintf@@YAHPAGIPBGZZ",
        target: "_snwprintf",
    },
    ExportTarget {
        export: "?swprintf@@YAHPA_WIPB_WZZ",
        target: "_snwprintf",
    },
    ExportTarget {
        export: "?terminate@@YAXXZ",
        target: "terminate",
    },
    ExportTarget {
        export: "?try_lock@critical_section@Concurrency@@QAA_NXZ",
        target: "critical_section_try_lock",
    },
    ExportTarget {
        export: "?try_lock@critical_section@Concurrency@@QAE_NXZ",
        target: "critical_section_try_lock",
    },
    ExportTarget {
        export: "?try_lock@critical_section@Concurrency@@QEAA_NXZ",
        target: "critical_section_try_lock",
    },
    ExportTarget {
        export: "?try_lock@reader_writer_lock@Concurrency@@QAA_NXZ",
        target: "reader_writer_lock_try_lock",
    },
    ExportTarget {
        export: "?try_lock@reader_writer_lock@Concurrency@@QAE_NXZ",
        target: "reader_writer_lock_try_lock",
    },
    ExportTarget {
        export: "?try_lock@reader_writer_lock@Concurrency@@QEAA_NXZ",
        target: "reader_writer_lock_try_lock",
    },
    ExportTarget {
        export: "?try_lock_for@critical_section@Concurrency@@QAA_NI@Z",
        target: "critical_section_try_lock_for",
    },
    ExportTarget {
        export: "?try_lock_for@critical_section@Concurrency@@QAE_NI@Z",
        target: "critical_section_try_lock_for",
    },
    ExportTarget {
        export: "?try_lock_for@critical_section@Concurrency@@QEAA_NI@Z",
        target: "critical_section_try_lock_for",
    },
    ExportTarget {
        export: "?try_lock_read@reader_writer_lock@Concurrency@@QAA_NXZ",
        target: "reader_writer_lock_try_lock_read",
    },
    ExportTarget {
        export: "?try_lock_read@reader_writer_lock@Concurrency@@QAE_NXZ",
        target: "reader_writer_lock_try_lock_read",
    },
    ExportTarget {
        export: "?try_lock_read@reader_writer_lock@Concurrency@@QEAA_NXZ",
        target: "reader_writer_lock_try_lock_read",
    },
    ExportTarget {
        export: "?unexpected@@YAXXZ",
        target: "unexpected",
    },
    ExportTarget {
        export: "?unlock@critical_section@Concurrency@@QAAXXZ",
        target: "critical_section_unlock",
    },
    ExportTarget {
        export: "?unlock@critical_section@Concurrency@@QAEXXZ",
        target: "critical_section_unlock",
    },
    ExportTarget {
        export: "?unlock@critical_section@Concurrency@@QEAAXXZ",
        target: "critical_section_unlock",
    },
    ExportTarget {
        export: "?unlock@reader_writer_lock@Concurrency@@QAAXXZ",
        target: "reader_writer_lock_unlock",
    },
    ExportTarget {
        export: "?unlock@reader_writer_lock@Concurrency@@QAEXXZ",
        target: "reader_writer_lock_unlock",
    },
    ExportTarget {
        export: "?unlock@reader_writer_lock@Concurrency@@QEAAXXZ",
        target: "reader_writer_lock_unlock",
    },
    ExportTarget {
        export: "?vswprintf@@YAHPA_WIPB_WPAD@Z",
        target: "_vsnwprintf",
    },
    ExportTarget {
        export: "?wait@Concurrency@@YAXI@Z",
        target: "Concurrency_wait",
    },
    ExportTarget {
        export: "?wait@_Condition_variable@details@Concurrency@@QAAXAAVcritical_section@3@@Z",
        target: "_Condition_variable_wait",
    },
    ExportTarget {
        export: "?wait@_Condition_variable@details@Concurrency@@QAEXAAVcritical_section@3@@Z",
        target: "_Condition_variable_wait",
    },
    ExportTarget {
        export: "?wait@_Condition_variable@details@Concurrency@@QEAAXAEAVcritical_section@3@@Z",
        target: "_Condition_variable_wait",
    },
    ExportTarget {
        export: "?wait@event@Concurrency@@QAAII@Z",
        target: "event_wait",
    },
    ExportTarget {
        export: "?wait@event@Concurrency@@QAEII@Z",
        target: "event_wait",
    },
    ExportTarget {
        export: "?wait@event@Concurrency@@QEAA_KI@Z",
        target: "event_wait",
    },
    ExportTarget {
        export: "?wait_for@_Condition_variable@details@Concurrency@@QAA_NAAVcritical_section@3@I@Z",
        target: "_Condition_variable_wait_for",
    },
    ExportTarget {
        export: "?wait_for@_Condition_variable@details@Concurrency@@QAE_NAAVcritical_section@3@I@Z",
        target: "_Condition_variable_wait_for",
    },
    ExportTarget {
        export: "?wait_for@_Condition_variable@details@Concurrency@@QEAA_NAEAVcritical_section@3@I@Z",
        target: "_Condition_variable_wait_for",
    },
    ExportTarget {
        export: "?wait_for_multiple@event@Concurrency@@SAIPAPAV12@I_NI@Z",
        target: "event_wait_for_multiple",
    },
    ExportTarget {
        export: "?wait_for_multiple@event@Concurrency@@SA_KPEAPEAV12@_K_NI@Z",
        target: "event_wait_for_multiple",
    },
    ExportTarget {
        export: "?what@exception@std@@UBAPBDXZ",
        target: "exception_what",
    },
    ExportTarget {
        export: "?what@exception@std@@UBEPBDXZ",
        target: "exception_what",
    },
    ExportTarget {
        export: "?what@exception@std@@UEBAPEBDXZ",
        target: "exception_what",
    },
    ExportTarget {
        export: "$I10_OUTPUT",
        target: "I10_OUTPUT",
    },
    ExportTarget {
        export: "_HUGE",
        target: "MSVCRT__HUGE",
    },
    ExportTarget {
        export: "__CxxFrameHandler2",
        target: "__CxxFrameHandler",
    },
    ExportTarget {
        export: "__CxxFrameHandler3",
        target: "__CxxFrameHandler",
    },
    ExportTarget {
        export: "__argc",
        target: "MSVCRT___argc",
    },
    ExportTarget {
        export: "__argv",
        target: "MSVCRT___argv",
    },
    ExportTarget {
        export: "__badioinfo",
        target: "MSVCRT___badioinfo",
    },
    ExportTarget {
        export: "__create_locale",
        target: "_create_locale",
    },
    ExportTarget {
        export: "__crtCaptureCurrentContext",
        target: "ntdll.RtlCaptureContext",
    },
    ExportTarget {
        export: "__daylight",
        target: "__p__daylight",
    },
    ExportTarget {
        export: "__dstbias",
        target: "__p__dstbias",
    },
    ExportTarget {
        export: "__free_locale",
        target: "_free_locale",
    },
    ExportTarget {
        export: "__get_current_locale",
        target: "_get_current_locale",
    },
    ExportTarget {
        export: "__initenv",
        target: "MSVCRT___initenv",
    },
    ExportTarget {
        export: "__jump_unwind",
        target: "ntdll.__jump_unwind",
    },
    ExportTarget {
        export: "__mb_cur_max",
        target: "MSVCRT___mb_cur_max",
    },
    ExportTarget {
        export: "__p__iob",
        target: "__iob_func",
    },
    ExportTarget {
        export: "__pioinfo",
        target: "MSVCRT___pioinfo",
    },
    ExportTarget {
        export: "__setlc_active",
        target: "MSVCRT___setlc_active",
    },
    ExportTarget {
        export: "__threadhandle",
        target: "kernel32.GetCurrentThread",
    },
    ExportTarget {
        export: "__threadid",
        target: "kernel32.GetCurrentThreadId",
    },
    ExportTarget {
        export: "__timezone",
        target: "__p__timezone",
    },
    ExportTarget {
        export: "__tzname",
        target: "__p__tzname",
    },
    ExportTarget {
        export: "__unguarded_readlc_active",
        target: "MSVCRT___unguarded_readlc_active",
    },
    ExportTarget {
        export: "__vswprintf_l",
        target: "_vswprintf_l",
    },
    ExportTarget {
        export: "__wargv",
        target: "MSVCRT___wargv",
    },
    ExportTarget {
        export: "__winitenv",
        target: "MSVCRT___winitenv",
    },
    ExportTarget {
        export: "_abnormal_termination",
        target: "__intrinsic_abnormal_termination",
    },
    ExportTarget {
        export: "_acmdln",
        target: "MSVCRT__acmdln",
    },
    ExportTarget {
        export: "_calloc_crt",
        target: "calloc",
    },
    ExportTarget {
        export: "_commode",
        target: "MSVCRT__commode",
    },
    ExportTarget {
        export: "_copysign",
        target: "copysign",
    },
    ExportTarget {
        export: "_copysignf",
        target: "copysignf",
    },
    ExportTarget {
        export: "__crt_debugger_hook",
        target: "_crt_debugger_hook",
    },
    ExportTarget {
        export: "_daylight",
        target: "MSVCRT___daylight",
    },
    ExportTarget {
        export: "_dstbias",
        target: "MSVCRT__dstbias",
    },
    ExportTarget {
        export: "_environ",
        target: "MSVCRT__environ",
    },
    ExportTarget {
        export: "_fmode",
        target: "MSVCRT__fmode",
    },
    ExportTarget {
        export: "_getc_nolock",
        target: "_fgetc_nolock",
    },
    ExportTarget {
        export: "_getdrives",
        target: "kernel32.GetLogicalDrives",
    },
    ExportTarget {
        export: "_getwc_nolock",
        target: "_fgetwc_nolock",
    },
    ExportTarget {
        export: "_iob",
        target: "MSVCRT__iob",
    },
    ExportTarget {
        export: "_ldclass",
        target: "_dclass",
    },
    ExportTarget {
        export: "_ldpcomp",
        target: "_dpcomp",
    },
    ExportTarget {
        export: "_ldsign",
        target: "_dsign",
    },
    ExportTarget {
        export: "_ldtest",
        target: "_dtest",
    },
    ExportTarget {
        export: "_libm_sse2_acos_precise",
        target: "__libm_sse2_acos",
    },
    ExportTarget {
        export: "_libm_sse2_asin_precise",
        target: "__libm_sse2_asin",
    },
    ExportTarget {
        export: "_libm_sse2_atan_precise",
        target: "__libm_sse2_atan",
    },
    ExportTarget {
        export: "_libm_sse2_cos_precise",
        target: "__libm_sse2_cos",
    },
    ExportTarget {
        export: "_libm_sse2_exp_precise",
        target: "__libm_sse2_exp",
    },
    ExportTarget {
        export: "_libm_sse2_log10_precise",
        target: "__libm_sse2_log10",
    },
    ExportTarget {
        export: "_libm_sse2_log_precise",
        target: "__libm_sse2_log",
    },
    ExportTarget {
        export: "_libm_sse2_pow_precise",
        target: "__libm_sse2_pow",
    },
    ExportTarget {
        export: "_libm_sse2_sin_precise",
        target: "__libm_sse2_sin",
    },
    ExportTarget {
        export: "_libm_sse2_sqrt_precise",
        target: "__libm_sse2_sqrt_precise",
    },
    ExportTarget {
        export: "_libm_sse2_tan_precise",
        target: "__libm_sse2_tan",
    },
    ExportTarget {
        export: "_logb",
        target: "logb",
    },
    ExportTarget {
        export: "_logbf",
        target: "logbf",
    },
    ExportTarget {
        export: "_longjmpex",
        target: "longjmp",
    },
    ExportTarget {
        export: "_lrotl",
        target: "MSVCRT__lrotl",
    },
    ExportTarget {
        export: "_lrotr",
        target: "MSVCRT__lrotr",
    },
    ExportTarget {
        export: "_malloc_crt",
        target: "malloc",
    },
    ExportTarget {
        export: "_mbctype",
        target: "MSVCRT_mbctype",
    },
    ExportTarget {
        export: "_nextafter",
        target: "nextafter",
    },
    ExportTarget {
        export: "_nextafterf",
        target: "nextafterf",
    },
    ExportTarget {
        export: "_pctype",
        target: "MSVCRT__pctype",
    },
    ExportTarget {
        export: "_pgmptr",
        target: "MSVCRT__pgmptr",
    },
    ExportTarget {
        export: "_putc_nolock",
        target: "_fputc_nolock",
    },
    ExportTarget {
        export: "_putwc_nolock",
        target: "_fputwc_nolock",
    },
    ExportTarget {
        export: "_pwctype",
        target: "MSVCRT__pwctype",
    },
    ExportTarget {
        export: "_realloc_crt",
        target: "realloc",
    },
    ExportTarget {
        export: "_rotl",
        target: "MSVCRT__rotl",
    },
    ExportTarget {
        export: "_rotl64",
        target: "MSVCRT__rotl64",
    },
    ExportTarget {
        export: "_rotr",
        target: "MSVCRT__rotr",
    },
    ExportTarget {
        export: "_rotr64",
        target: "MSVCRT__rotr64",
    },
    ExportTarget {
        export: "_strtoimax_l",
        target: "_strtoi64_l",
    },
    ExportTarget {
        export: "_strtold_l",
        target: "_strtod_l",
    },
    ExportTarget {
        export: "_strtoll_l",
        target: "_strtoi64_l",
    },
    ExportTarget {
        export: "_strtoull_l",
        target: "_strtoui64_l",
    },
    ExportTarget {
        export: "_strtoumax_l",
        target: "_strtoui64_l",
    },
    ExportTarget {
        export: "_sys_errlist",
        target: "MSVCRT__sys_errlist",
    },
    ExportTarget {
        export: "_sys_nerr",
        target: "MSVCRT__sys_nerr",
    },
    ExportTarget {
        export: "_timezone",
        target: "MSVCRT___timezone",
    },
    ExportTarget {
        export: "_tzname",
        target: "MSVCRT__tzname",
    },
    ExportTarget {
        export: "_wcmdln",
        target: "MSVCRT__wcmdln",
    },
    ExportTarget {
        export: "_wcstoimax_l",
        target: "_wcstoi64_l",
    },
    ExportTarget {
        export: "_wcstold_l",
        target: "_wcstod_l",
    },
    ExportTarget {
        export: "_wcstoll_l",
        target: "_wcstoi64_l",
    },
    ExportTarget {
        export: "_wcstoull_l",
        target: "_wcstoui64_l",
    },
    ExportTarget {
        export: "_wcstoumax_l",
        target: "_wcstoui64_l",
    },
    ExportTarget {
        export: "_wctype",
        target: "MSVCRT__wctype",
    },
    ExportTarget {
        export: "_wenviron",
        target: "MSVCRT__wenviron",
    },
    ExportTarget {
        export: "_wpgmptr",
        target: "MSVCRT__wpgmptr",
    },
    ExportTarget {
        export: "acosh",
        target: "MSVCRT_acosh",
    },
    ExportTarget {
        export: "acoshf",
        target: "MSVCRT_acoshf",
    },
    ExportTarget {
        export: "acoshl",
        target: "MSVCRT_acosh",
    },
    ExportTarget {
        export: "asin",
        target: "MSVCRT_asin",
    },
    ExportTarget {
        export: "asinhl",
        target: "asinh",
    },
    ExportTarget {
        export: "atanh",
        target: "MSVCRT_atanh",
    },
    ExportTarget {
        export: "atanhf",
        target: "MSVCRT_atanhf",
    },
    ExportTarget {
        export: "atanhl",
        target: "MSVCRT_atanh",
    },
    ExportTarget {
        export: "atexit",
        target: "MSVCRT_atexit",
    },
    ExportTarget {
        export: "cbrtl",
        target: "cbrt",
    },
    ExportTarget {
        export: "copysignl",
        target: "copysign",
    },
    ExportTarget {
        export: "erfcl",
        target: "erfc",
    },
    ExportTarget {
        export: "erfl",
        target: "erf",
    },
    ExportTarget {
        export: "exp2l",
        target: "exp2",
    },
    ExportTarget {
        export: "expm1l",
        target: "expm1",
    },
    ExportTarget {
        export: "fdiml",
        target: "fdim",
    },
    ExportTarget {
        export: "fmal",
        target: "fma",
    },
    ExportTarget {
        export: "fmaxl",
        target: "fmax",
    },
    ExportTarget {
        export: "fminl",
        target: "fmin",
    },
    ExportTarget {
        export: "ilogbl",
        target: "ilogb",
    },
    ExportTarget {
        export: "is_wctype",
        target: "iswctype",
    },
    ExportTarget {
        export: "lgammal",
        target: "lgamma",
    },
    ExportTarget {
        export: "llrintl",
        target: "llrint",
    },
    ExportTarget {
        export: "llroundl",
        target: "llround",
    },
    ExportTarget {
        export: "log1pl",
        target: "log1p",
    },
    ExportTarget {
        export: "log2l",
        target: "log2",
    },
    ExportTarget {
        export: "logbl",
        target: "logb",
    },
    ExportTarget {
        export: "lrintl",
        target: "lrint",
    },
    ExportTarget {
        export: "lroundl",
        target: "lround",
    },
    ExportTarget {
        export: "mbstowcs_s",
        target: "_mbstowcs_s",
    },
    ExportTarget {
        export: "nanl",
        target: "nan",
    },
    ExportTarget {
        export: "nearbyintl",
        target: "nearbyint",
    },
    ExportTarget {
        export: "nextafterl",
        target: "nextafter",
    },
    ExportTarget {
        export: "nexttoward",
        target: "__nexttoward",
    },
    ExportTarget {
        export: "nexttowardf",
        target: "__nexttowardf",
    },
    ExportTarget {
        export: "nexttowardl",
        target: "__nexttoward",
    },
    ExportTarget {
        export: "putwc",
        target: "fputwc",
    },
    ExportTarget {
        export: "putwchar",
        target: "_fputwchar",
    },
    ExportTarget {
        export: "remainder",
        target: "MSVCRT_remainder",
    },
    ExportTarget {
        export: "remainderf",
        target: "MSVCRT_remainderf",
    },
    ExportTarget {
        export: "remainderl",
        target: "MSVCRT_remainder",
    },
    ExportTarget {
        export: "remquol",
        target: "remquo",
    },
    ExportTarget {
        export: "rintl",
        target: "rint",
    },
    ExportTarget {
        export: "roundl",
        target: "round",
    },
    ExportTarget {
        export: "scalbln",
        target: "_scalb",
    },
    ExportTarget {
        export: "scalblnf",
        target: "_scalbf",
    },
    ExportTarget {
        export: "scalblnl",
        target: "_scalb",
    },
    ExportTarget {
        export: "scalbn",
        target: "_scalb",
    },
    ExportTarget {
        export: "scalbnf",
        target: "_scalbf",
    },
    ExportTarget {
        export: "scalbnl",
        target: "_scalb",
    },
    ExportTarget {
        export: "setjmp",
        target: "_setjmp",
    },
    ExportTarget {
        export: "sqrt",
        target: "MSVCRT_sqrt",
    },
    ExportTarget {
        export: "sqrtf",
        target: "MSVCRT_sqrtf",
    },
    ExportTarget {
        export: "strtoimax",
        target: "_strtoi64",
    },
    ExportTarget {
        export: "strtold",
        target: "strtod",
    },
    ExportTarget {
        export: "strtoll",
        target: "_strtoi64",
    },
    ExportTarget {
        export: "strtoull",
        target: "_strtoui64",
    },
    ExportTarget {
        export: "strtoumax",
        target: "_strtoui64",
    },
    ExportTarget {
        export: "tanh",
        target: "MSVCRT_tanh",
    },
    ExportTarget {
        export: "tanhf",
        target: "MSVCRT_tanhf",
    },
    ExportTarget {
        export: "tgammal",
        target: "tgamma",
    },
    ExportTarget {
        export: "truncl",
        target: "trunc",
    },
    ExportTarget {
        export: "vsscanf",
        target: "MSVCRT_vsscanf",
    },
    ExportTarget {
        export: "wcstoimax",
        target: "_wcstoi64",
    },
    ExportTarget {
        export: "wcstold",
        target: "wcstod",
    },
    ExportTarget {
        export: "wcstoll",
        target: "_wcstoi64",
    },
    ExportTarget {
        export: "wcstoull",
        target: "_wcstoui64",
    },
    ExportTarget {
        export: "wcstoumax",
        target: "_wcstoui64",
    },
];

/// Resolve an export with an explicit target in Wine’s `msvcr120.spec`.
///
/// Exports without an explicit trailing target, along with unknown names, return `None`.
/// Forward targets remain qualified as `module.symbol`; matching is case-sensitive.
pub fn resolve_export_target(export: &str) -> Option<&'static str> {
    EXPORT_TARGETS
        .iter()
        .find(|entry| entry.export == export)
        .map(|entry| entry.target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn resolves_symbol_aliases_and_data_exports() {
        assert_eq!(resolve_export_target("_malloc_crt"), Some("malloc"));
        assert_eq!(resolve_export_target("_copysign"), Some("copysign"));
        assert_eq!(resolve_export_target("putwc"), Some("fputwc"));
        assert_eq!(resolve_export_target("atexit"), Some("MSVCRT_atexit"));
        assert_eq!(resolve_export_target("__argc"), Some("MSVCRT___argc"));
    }

    #[test]
    fn resolves_module_qualified_forward_targets() {
        assert_eq!(
            resolve_export_target("__crtCaptureCurrentContext"),
            Some("ntdll.RtlCaptureContext")
        );
        assert_eq!(
            resolve_export_target("__threadhandle"),
            Some("kernel32.GetCurrentThread")
        );
    }

    #[test]
    fn misses_unmapped_exports_and_preserves_case_sensitivity() {
        assert_eq!(resolve_export_target("malloc"), None);
        assert_eq!(resolve_export_target("not_an_msvcr120_export"), None);
        assert_eq!(resolve_export_target("_Malloc_crt"), None);
    }

    #[test]
    fn export_targets_are_unique_and_match_the_spec_inventory() {
        assert_eq!(EXPORT_TARGETS.len(), 715);
        let exports: HashSet<_> = EXPORT_TARGETS.iter().map(|entry| entry.export).collect();
        assert_eq!(exports.len(), EXPORT_TARGETS.len());
        assert!(EXPORT_TARGETS
            .iter()
            .all(|entry| !entry.export.is_empty() && !entry.target.is_empty()));
    }
}
