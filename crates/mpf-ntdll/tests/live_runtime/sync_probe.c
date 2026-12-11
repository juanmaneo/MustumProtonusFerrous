/*
 * Native NT ABI oracle, not Win32 wait wrappers. Build/run instructions are in
 * ../live_runtime_oracle.rs. Explicit declarations keep the same probe usable
 * with both MinGW and Wine SDK headers, which expose different NT subsets.
 */
#include <windows.h>
#include <inttypes.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

NTSYSAPI LONG NTAPI NtCreateEvent(HANDLE *handle, ACCESS_MASK access,
				  const void *attributes, ULONG kind,
				  BOOLEAN initial);
NTSYSAPI LONG NTAPI NtSetEvent(HANDLE handle, LONG *previous);
NTSYSAPI LONG NTAPI NtResetEvent(HANDLE handle, LONG *previous);
NTSYSAPI LONG NTAPI NtQueryEvent(HANDLE handle, ULONG information_class,
				 void *information, ULONG size,
				 ULONG *returned);
NTSYSAPI LONG NTAPI NtCreateSemaphore(HANDLE *handle, ACCESS_MASK access,
				      const void *attributes, LONG initial,
				      LONG maximum);
NTSYSAPI LONG NTAPI NtReleaseSemaphore(HANDLE handle, LONG count,
				       LONG *previous);
NTSYSAPI LONG NTAPI NtQuerySemaphore(HANDLE handle, ULONG information_class,
				     void *information, ULONG size,
				     ULONG *returned);
NTSYSAPI LONG NTAPI NtCreateMutant(HANDLE *handle, ACCESS_MASK access,
				   const void *attributes,
				   BOOLEAN initial_owner);
NTSYSAPI LONG NTAPI NtReleaseMutant(HANDLE handle, LONG *previous);
NTSYSAPI LONG NTAPI NtQueryMutant(HANDLE handle, ULONG information_class,
				  void *information, ULONG size,
				  ULONG *returned);
NTSYSAPI LONG NTAPI
NtSignalAndWaitForSingleObject(HANDLE signal, HANDLE wait, BOOLEAN alertable,
			       const LARGE_INTEGER *timeout);
NTSYSAPI LONG NTAPI NtWaitForSingleObject(HANDLE handle, BOOLEAN alertable,
					  const LARGE_INTEGER *timeout);
NTSYSAPI LONG NTAPI NtWaitForMultipleObjects(ULONG count, const HANDLE *handles,
					     ULONG mode, BOOLEAN alertable,
					     const LARGE_INTEGER *timeout);
NTSYSAPI LONG NTAPI NtDuplicateObject(HANDLE source_process, HANDLE source,
				      HANDLE target_process, HANDLE *target,
				      ACCESS_MASK access, ULONG attributes,
				      ULONG options);
NTSYSAPI LONG NTAPI NtClose(HANDLE handle);

enum {
	QUERY_STATE = 1,
	ALL_RIGHTS = SYNCHRONIZE | 3,
	NOTIFICATION = 0,
	SYNCHRONIZATION = 1,
	WAIT_ALL = 0,
	WAIT_ANY = 1,
};

struct event_information {
	ULONG kind;
	LONG state;
};

struct semaphore_information {
	LONG current;
	LONG maximum;
};

static void observe(const char *name, LONG value)
{
	if (printf("%s=%08" PRIx32 "\n", name, (uint32_t)value) < 0)
		exit(2);
}

static void require_success(LONG status, const char *operation)
{
	if (status >= 0)
		return;
	if (fprintf(stderr, "%s failed: %08" PRIx32 "\n", operation,
		    (uint32_t)status) < 0)
		exit(2);
	exit(2);
}

static HANDLE event(ULONG kind, BOOLEAN initial)
{
	HANDLE handle = NULL;

	require_success(NtCreateEvent(&handle, ALL_RIGHTS, NULL, kind, initial),
			"NtCreateEvent");
	return handle;
}

static HANDLE semaphore(LONG initial, LONG maximum)
{
	HANDLE handle = NULL;

	require_success(
		NtCreateSemaphore(&handle, ALL_RIGHTS, NULL, initial, maximum),
		"NtCreateSemaphore");
	return handle;
}

static HANDLE duplicate(HANDLE source, ACCESS_MASK access)
{
	HANDLE handle = NULL;

	require_success(NtDuplicateObject(GetCurrentProcess(), source,
					  GetCurrentProcess(), &handle, access,
					  0, 0),
			"NtDuplicateObject");
	return handle;
}

static LONG event_state(HANDLE handle)
{
	struct event_information information = {0};

	require_success(NtQueryEvent(handle, 0, &information,
				     sizeof(information), NULL),
			"NtQueryEvent");
	return information.state;
}

static LONG semaphore_count(HANDLE handle)
{
	struct semaphore_information information = {0};

	require_success(NtQuerySemaphore(handle, 0, &information,
					 sizeof(information), NULL),
			"NtQuerySemaphore");
	return information.current;
}

static LONG wait_set(ULONG count, const HANDLE *handles, ULONG mode)
{
	LARGE_INTEGER timeout = {.QuadPart = 0};

	return NtWaitForMultipleObjects(count, handles, mode, FALSE, &timeout);
}

static LONG wait_one(HANDLE handle)
{
	LARGE_INTEGER timeout = {.QuadPart = 0};

	return NtWaitForSingleObject(handle, FALSE, &timeout);
}

static LONG set_event(HANDLE handle)
{
	LONG previous = -1;

	require_success(NtSetEvent(handle, &previous), "NtSetEvent");
	return previous;
}

static void close_handle(HANDLE handle)
{
	require_success(NtClose(handle), "NtClose");
}

static HANDLE mutant(BOOLEAN owned)
{
	HANDLE handle = NULL;

	require_success(
		NtCreateMutant(&handle, QUERY_STATE | SYNCHRONIZE, NULL, owned),
		"NtCreateMutant");
	return handle;
}

static LONG mutant_count(HANDLE handle)
{
	struct {
		LONG count;
		BOOLEAN owned;
		BOOLEAN abandoned;
	} information = {0};

	require_success(NtQueryMutant(handle, 0, &information,
				      sizeof(information), NULL),
			"NtQueryMutant");
	return information.count;
}

static LONG signal_wait(HANDLE signal, HANDLE wait, LONGLONG ticks)
{
	LARGE_INTEGER timeout = {.QuadPart = ticks};

	return NtSignalAndWaitForSingleObject(signal, wait, FALSE, &timeout);
}

static void wait_any_aliases()
{
	HANDLE ready = event(SYNCHRONIZATION, TRUE);
	HANDLE blocked = event(SYNCHRONIZATION, FALSE);
	HANDLE alias = duplicate(blocked, ALL_RIGHTS);
	HANDLE original_order[] = {blocked, alias, ready};
	HANDLE aliases[] = {alias, blocked, alias};
	HANDLE repeated[] = {blocked, blocked, blocked};

	observe("any.original_index", wait_set(3, original_order, WAIT_ANY));
	observe("any.ready_consumed", event_state(ready));
	observe("any.set_alias_previous", set_event(alias));
	observe("any.first_alias", wait_set(3, aliases, WAIT_ANY));
	observe("any.signal_consumed_once", wait_one(blocked));
	observe("any.set_original_previous", set_event(blocked));
	observe("any.repeated_token", wait_set(3, repeated, WAIT_ANY));
	observe("any.repeated_consumed_once", wait_one(alias));
	close_handle(alias);
	close_handle(blocked);
	close_handle(ready);
}

static void wait_all_aliases()
{
	HANDLE ready = event(SYNCHRONIZATION, TRUE);
	HANDLE alias = duplicate(ready, ALL_RIGHTS);
	HANDLE repeated[] = {ready, ready};
	HANDLE aliases[] = {ready, alias};
	HANDLE units = semaphore(2, 3);
	HANDLE units_alias = duplicate(units, ALL_RIGHTS);
	HANDLE semaphore_aliases[] = {units, units_alias};

	observe("all.repeated_token", wait_set(2, repeated, WAIT_ALL));
	observe("all.event_alias", wait_set(2, aliases, WAIT_ALL));
	observe("all.event_not_consumed", event_state(ready));
	observe("all.semaphore_alias",
		wait_set(2, semaphore_aliases, WAIT_ALL));
	observe("all.semaphore_not_consumed", semaphore_count(units));
	close_handle(units_alias);
	close_handle(units);
	close_handle(alias);
	close_handle(ready);
}

static void semaphore_atomicity()
{
	HANDLE units = semaphore(2, 3);
	HANDLE alias = duplicate(units, ALL_RIGHTS);
	HANDLE gate = event(SYNCHRONIZATION, FALSE);
	HANDLE aliases[] = {alias, units, alias};
	HANDLE all[] = {units, gate};
	LONG previous = -1;

	observe("semaphore.any_alias", wait_set(3, aliases, WAIT_ANY));
	observe("semaphore.one_unit_consumed", semaphore_count(units));
	observe("semaphore.release", NtReleaseSemaphore(alias, 2, &previous));
	observe("semaphore.release_previous", previous);
	observe("semaphore.limit", NtReleaseSemaphore(units, 1, &previous));
	observe("semaphore.limit_count", semaphore_count(alias));
	observe("semaphore.overflow",
		NtReleaseSemaphore(alias, INT_MAX, &previous));
	observe("semaphore.overflow_count", semaphore_count(units));
	observe("semaphore.all_timeout", wait_set(2, all, WAIT_ALL));
	observe("semaphore.all_timeout_count", semaphore_count(units));
	observe("semaphore.set_gate_previous", set_event(gate));
	observe("semaphore.all_success", wait_set(2, all, WAIT_ALL));
	observe("semaphore.all_success_count", semaphore_count(alias));
	observe("semaphore.all_gate_consumed", event_state(gate));
	close_handle(gate);
	close_handle(alias);
	close_handle(units);
}

static void event_shared_state()
{
	HANDLE source = event(NOTIFICATION, FALSE);
	HANDLE alias = duplicate(source, ALL_RIGHTS);
	LONG previous = -1;

	observe("event.set_alias_previous", set_event(alias));
	observe("event.source_state", event_state(source));
	observe("event.source_wait", wait_one(source));
	observe("event.alias_wait", wait_one(alias));
	require_success(NtResetEvent(source, &previous), "NtResetEvent");
	observe("event.reset_source_previous", previous);
	observe("event.alias_reset_state", event_state(alias));
	close_handle(source);
	observe("event.surviving_alias_previous", set_event(alias));
	observe("event.surviving_alias_wait", wait_one(alias));
	close_handle(alias);
}

static void access_ordering()
{
	HANDLE ready = event(SYNCHRONIZATION, TRUE);
	HANDLE denied = duplicate(ready, QUERY_STATE);
	HANDLE closed = duplicate(ready, ALL_RIGHTS);
	HANDLE units = semaphore(0, 1);
	HANDLE no_rights = duplicate(units, 0);
	HANDLE denied_set[] = {ready, denied};
	HANDLE invalid_set[] = {ready, ready, closed};
	struct event_information information = {0};
	LONG previous = -1;

	close_handle(closed);
	observe("access.later_alias_denied", wait_set(2, denied_set, WAIT_ANY));
	observe("access.denied_preserves_signal", event_state(ready));
	observe("access.later_alias_invalid",
		wait_set(3, invalid_set, WAIT_ANY));
	observe("access.invalid_preserves_signal", event_state(ready));
	observe("access.modify_denied", NtSetEvent(denied, &previous));
	observe("access.type_before_modify", NtSetEvent(no_rights, &previous));
	observe("access.type_before_query",
		NtQueryEvent(no_rights, 0, &information, sizeof(information),
			     NULL));
	observe("access.parameter_before_rights",
		NtReleaseSemaphore(no_rights, 0, &previous));
	observe("access.semaphore_modify_denied",
		NtReleaseSemaphore(no_rights, 1, &previous));
	observe("access.parameter_before_handle",
		NtReleaseSemaphore(closed, 0, &previous));
	observe("access.negative_before_handle",
		NtReleaseSemaphore(closed, -1, &previous));
	observe("access.positive_invalid_handle",
		NtReleaseSemaphore(closed, 1, &previous));
	observe("access.valid_signal_survives", wait_one(ready));
	close_handle(no_rights);
	close_handle(units);
	close_handle(denied);
	close_handle(ready);
}

static DWORD WINAPI release_nonowner(void *context)
{
	LONG previous = -1;

	return (DWORD)NtReleaseMutant(context, &previous);
}

static void mutant_permissions()
{
	HANDLE owned = NULL;
	HANDLE alias;
	HANDLE worker;
	DWORD worker_status = 0;
	LONG previous = -1;

	require_success(
		NtCreateMutant(&owned, QUERY_STATE | SYNCHRONIZE, NULL, TRUE),
		"NtCreateMutant");
	alias = duplicate(owned, 0);
	observe("mutant.no_rights_wait", wait_one(alias));
	worker = CreateThread(NULL, 0, release_nonowner, alias, 0, NULL);
	if (!worker)
		exit(2);
	if (WaitForSingleObject(worker, 3000) != WAIT_OBJECT_0)
		exit(2);
	if (!GetExitCodeThread(worker, &worker_status))
		exit(2);
	/* LONG and DWORD carry the same NTSTATUS bits across the thread ABI. */
	observe("mutant.nonowner_release", (LONG)worker_status);
	close_handle(worker);
	observe("mutant.owner_release_no_rights",
		NtReleaseMutant(alias, &previous));
	observe("mutant.release_previous", previous);
	observe("mutant.unowned_release", NtReleaseMutant(alias, &previous));
	observe("mutant.reacquire", wait_one(owned));
	observe("mutant.release_again_no_rights",
		NtReleaseMutant(alias, &previous));
	close_handle(alias);
	close_handle(owned);
}

static void signal_wait_validation()
{
	HANDLE source = event(SYNCHRONIZATION, FALSE);
	HANDLE ready = event(SYNCHRONIZATION, TRUE);
	HANDLE denied_signal = duplicate(source, QUERY_STATE);
	HANDLE denied_wait = duplicate(ready, QUERY_STATE);
	HANDLE full = semaphore(1, 1);
	HANDLE denied_semaphore = duplicate(full, QUERY_STATE);
	HANDLE unowned = mutant(FALSE);
	HANDLE owned = mutant(TRUE);
	HANDLE zero_rights = duplicate(owned, 0);
	HANDLE invalid_signal = event(NOTIFICATION, FALSE);
	HANDLE invalid_wait = event(NOTIFICATION, FALSE);

	/*
	 * Native values can be reused; allocate all handles before closing.
	 */
	close_handle(invalid_signal);
	close_handle(invalid_wait);
	observe("sw.invalid_signal_ready",
		signal_wait(invalid_signal, ready, 0));
	observe("sw.signal_invalid_wait", signal_wait(source, invalid_wait, 0));
	observe("sw.invalid_wait_source_state", event_state(source));
	observe("sw.both_invalid",
		signal_wait(invalid_signal, invalid_wait, 0));
	observe("sw.denied_signal_invalid_wait",
		signal_wait(denied_signal, invalid_wait, 0));
	observe("sw.invalid_signal_denied_wait",
		signal_wait(invalid_signal, denied_wait, 0));
	observe("sw.signal_denied_wait", signal_wait(source, denied_wait, 0));
	observe("sw.denied_wait_source_state", event_state(source));
	observe("sw.denied_signal_ready", signal_wait(denied_signal, ready, 0));
	observe("sw.full_invalid_wait", signal_wait(full, invalid_wait, 0));
	observe("sw.full_denied_wait", signal_wait(full, denied_wait, 0));
	observe("sw.denied_semaphore_invalid_wait",
		signal_wait(denied_semaphore, invalid_wait, 0));
	observe("sw.unowned_invalid_wait",
		signal_wait(unowned, invalid_wait, 0));
	observe("sw.unowned_denied_wait", signal_wait(unowned, denied_wait, 0));
	observe("sw.owned_invalid_wait",
		signal_wait(zero_rights, invalid_wait, 0));
	observe("sw.invalid_wait_mutant_count", mutant_count(owned));
	observe("sw.validation_ready_state", event_state(ready));
	observe("sw.validation_full_count", semaphore_count(full));
	close_handle(zero_rights);
	close_handle(owned);
	close_handle(unowned);
	close_handle(denied_semaphore);
	close_handle(full);
	close_handle(denied_wait);
	close_handle(denied_signal);
	close_handle(ready);
	close_handle(source);
}

static void signal_wait_effects()
{
	HANDLE source = event(NOTIFICATION, FALSE);
	HANDLE blocked = event(SYNCHRONIZATION, FALSE);
	HANDLE ready = event(SYNCHRONIZATION, TRUE);
	HANDLE units = semaphore(0, 2);
	HANDLE full = semaphore(1, 1);
	HANDLE owned = mutant(TRUE);
	HANDLE zero_rights = duplicate(owned, 0);
	LONG previous = -1;

	observe("sw.event_timeout", signal_wait(source, blocked, -150000));
	observe("sw.timeout_source_state", event_state(source));
	observe("sw.timeout_target_state", event_state(blocked));
	require_success(NtResetEvent(source, &previous), "NtResetEvent");
	observe("sw.event_ready", signal_wait(source, ready, 0));
	observe("sw.ready_source_state", event_state(source));
	observe("sw.ready_target_state", event_state(ready));
	observe("sw.semaphore_timeout", signal_wait(units, blocked, 0));
	observe("sw.timeout_semaphore_count", semaphore_count(units));
	require_success(NtSetEvent(ready, &previous), "NtSetEvent");
	observe("sw.semaphore_ready", signal_wait(units, ready, 0));
	observe("sw.ready_semaphore_count", semaphore_count(units));
	observe("sw.semaphore_target_state", event_state(ready));
	require_success(NtSetEvent(ready, &previous), "NtSetEvent");
	observe("sw.semaphore_full_ready", signal_wait(full, ready, 0));
	observe("sw.full_semaphore_count", semaphore_count(full));
	observe("sw.full_target_state", event_state(ready));
	observe("sw.zero_rights_mutant_blocked",
		signal_wait(zero_rights, blocked, 0));
	observe("sw.zero_rights_mutant_count", mutant_count(owned));
	observe("sw.zero_rights_mutant_retry",
		signal_wait(zero_rights, ready, 0));
	observe("sw.zero_rights_target_state", event_state(ready));
	observe("sw.mutant_reacquire", wait_one(owned));
	observe("sw.zero_rights_mutant_ready",
		signal_wait(zero_rights, ready, 0));
	observe("sw.ready_mutant_count", mutant_count(owned));
	observe("sw.mutant_target_state", event_state(ready));
	close_handle(zero_rights);
	close_handle(owned);
	close_handle(full);
	close_handle(units);
	close_handle(ready);
	close_handle(blocked);
	close_handle(source);
}

static void signal_wait_access_bits()
{
	HANDLE ready = event(SYNCHRONIZATION, TRUE);
	HANDLE blocked = event(SYNCHRONIZATION, FALSE);
	HANDLE source = event(NOTIFICATION, FALSE);
	HANDLE modifier = duplicate(source, 2);
	HANDLE units = semaphore(0, 2);
	HANDLE semaphore_modifier = duplicate(units, 2);
	HANDLE query_owned = mutant(TRUE);
	HANDLE query_alias = duplicate(query_owned, QUERY_STATE);
	HANDLE sync_owned = mutant(TRUE);
	HANDLE sync_alias = duplicate(sync_owned, SYNCHRONIZE);
	HANDLE unowned = mutant(FALSE);
	LONG previous = -1;

	observe("sw.modify_only_event", signal_wait(modifier, ready, 0));
	observe("sw.modify_only_event_state", event_state(source));
	observe("sw.modify_only_event_target", event_state(ready));
	require_success(NtSetEvent(ready, &previous), "NtSetEvent");
	observe("sw.modify_only_semaphore",
		signal_wait(semaphore_modifier, ready, 0));
	observe("sw.modify_only_semaphore_count", semaphore_count(units));
	observe("sw.modify_only_semaphore_target", event_state(ready));
	require_success(NtSetEvent(ready, &previous), "NtSetEvent");
	observe("sw.query_only_mutant", signal_wait(query_alias, ready, 0));
	observe("sw.query_only_mutant_count", mutant_count(query_owned));
	observe("sw.query_only_mutant_target", event_state(ready));
	observe("sw.query_mutant_reacquire", wait_one(query_owned));
	observe("sw.query_mutant_timeout",
		signal_wait(query_alias, blocked, 0));
	observe("sw.query_mutant_timeout_count", mutant_count(query_owned));
	require_success(NtSetEvent(ready, &previous), "NtSetEvent");
	observe("sw.sync_only_mutant", signal_wait(sync_alias, ready, 0));
	observe("sw.sync_only_mutant_count", mutant_count(sync_owned));
	observe("sw.sync_only_mutant_target", event_state(ready));
	observe("sw.sync_mutant_reacquire", wait_one(sync_owned));
	observe("sw.sync_mutant_timeout", signal_wait(sync_alias, blocked, 0));
	observe("sw.sync_mutant_timeout_count", mutant_count(sync_owned));
	require_success(NtSetEvent(ready, &previous), "NtSetEvent");
	observe("sw.unowned_permitted_mutant", signal_wait(unowned, ready, 0));
	observe("sw.unowned_permitted_mutant_target", event_state(ready));
	close_handle(unowned);
	close_handle(sync_alias);
	close_handle(sync_owned);
	close_handle(query_alias);
	close_handle(query_owned);
	close_handle(semaphore_modifier);
	close_handle(units);
	close_handle(modifier);
	close_handle(source);
	close_handle(blocked);
	close_handle(ready);
}

struct signal_wait_parameters {
	HANDLE signal;
	HANDLE wait;
};

static DWORD WINAPI signal_wait_nonowner(void *context)
{
	const struct signal_wait_parameters *parameters = context;

	return (DWORD)signal_wait(parameters->signal, parameters->wait, 0);
}

static void signal_wait_ownership()
{
	HANDLE owned = mutant(TRUE);
	HANDLE ready = event(SYNCHRONIZATION, TRUE);
	struct signal_wait_parameters parameters = {owned, ready};
	HANDLE worker = CreateThread(NULL, 0, signal_wait_nonowner, &parameters,
				     0, NULL);
	DWORD worker_status = 0;

	if (!worker)
		exit(2);
	if (WaitForSingleObject(worker, 3000) != WAIT_OBJECT_0)
		exit(2);
	if (!GetExitCodeThread(worker, &worker_status))
		exit(2);
	observe("sw.nonowner_mutant", (LONG)worker_status);
	observe("sw.nonowner_mutant_count", mutant_count(owned));
	observe("sw.nonowner_mutant_target", event_state(ready));
	close_handle(worker);
	close_handle(ready);
	close_handle(owned);
}

static void signal_wait_same_object()
{
	HANDLE automatic = event(SYNCHRONIZATION, FALSE);
	HANDLE auto_alias = duplicate(automatic, ALL_RIGHTS);
	HANDLE manual = event(NOTIFICATION, FALSE);
	HANDLE manual_alias = duplicate(manual, ALL_RIGHTS);
	HANDLE units = semaphore(0, 2);
	HANDLE units_alias = duplicate(units, ALL_RIGHTS);
	HANDLE full = semaphore(2, 2);

	observe("sw.same_auto", signal_wait(automatic, automatic, 0));
	observe("sw.same_auto_state", event_state(automatic));
	observe("sw.alias_auto", signal_wait(auto_alias, automatic, 0));
	observe("sw.alias_auto_state", event_state(auto_alias));
	observe("sw.same_manual", signal_wait(manual, manual, 0));
	observe("sw.same_manual_state", event_state(manual));
	observe("sw.alias_manual", signal_wait(manual_alias, manual, 0));
	observe("sw.alias_manual_state", event_state(manual_alias));
	observe("sw.same_semaphore", signal_wait(units, units, 0));
	observe("sw.same_semaphore_count", semaphore_count(units));
	observe("sw.alias_semaphore", signal_wait(units_alias, units, 0));
	observe("sw.alias_semaphore_count", semaphore_count(units_alias));
	observe("sw.same_full_semaphore", signal_wait(full, full, 0));
	observe("sw.same_full_semaphore_count", semaphore_count(full));
	close_handle(full);
	close_handle(units_alias);
	close_handle(units);
	close_handle(manual_alias);
	close_handle(manual);
	close_handle(auto_alias);
	close_handle(automatic);
}

static void signal_wait_native_type()
{
	HANDLE ready = event(SYNCHRONIZATION, TRUE);
	HANDLE denied_wait = duplicate(ready, QUERY_STATE);
	HANDLE invalid_wait = event(NOTIFICATION, FALSE);
	HANDLE process = GetCurrentProcess();
	LONG ready_status;
	LONG invalid_status;
	LONG denied_status;

	close_handle(invalid_wait);
	ready_status = signal_wait(process, ready, 0);
	invalid_status = signal_wait(process, invalid_wait, 0);
	denied_status = signal_wait(process, denied_wait, 0);
	/*
	 * Runtime has no process handles. These three stderr rows assert native
	 * ABI results only, never Rust runtime equivalence.
	 */
	if (fprintf(stderr,
		    "sw.native.process_signal_ready=%08" PRIx32 "\n"
		    "sw.native.process_signal_invalid_wait=%08" PRIx32 "\n"
		    "sw.native.process_signal_denied_wait=%08" PRIx32 "\n",
		    (uint32_t)ready_status, (uint32_t)invalid_status,
		    (uint32_t)denied_status) < 0)
		exit(2);
	close_handle(denied_wait);
	close_handle(ready);
}

int main()
{
	wait_any_aliases();
	wait_all_aliases();
	semaphore_atomicity();
	event_shared_state();
	access_ordering();
	mutant_permissions();
	signal_wait_validation();
	signal_wait_effects();
	signal_wait_access_bits();
	signal_wait_ownership();
	signal_wait_same_object();
	signal_wait_native_type();
	if (fflush(stdout) != 0)
		return 2;
	if (fflush(stderr) != 0)
		return 2;
	return 0;
}
