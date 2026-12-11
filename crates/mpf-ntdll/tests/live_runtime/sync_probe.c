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

int main()
{
	wait_any_aliases();
	wait_all_aliases();
	semaphore_atomicity();
	event_shared_state();
	access_ordering();
	mutant_permissions();
	if (fflush(stdout) != 0)
		return 2;
	return 0;
}
