/* Real caller-side SEH, compiled separately with Clang's MS extensions. */
#include <windows.h>
#include <excpt.h>
#include <stdint.h>
#include <stdio.h>
#include "caller_seh.h"

#ifdef _WIN64
#define READ_SP(v) __asm__ __volatile__("mov %%rsp,%0" : "=r"(v))
#else
#define READ_SP(v) __asm__ __volatile__("mov %%esp,%0" : "=r"(v))
#endif
#define NOINLINE __declspec(noinline)

static DWORD expected_code;
static ULONG_PTR expected_operation, expected_address;
static unsigned filters, caught, finalizers, abnormal, inner_guards, returned;

static void fail(const char *message)
{
    fprintf(stderr, "caller SEH failure: %s\n", message);
    ExitProcess(91);
}
static int filter(EXCEPTION_POINTERS *p)
{
    EXCEPTION_RECORD *r = p->ExceptionRecord;
    ++filters;
    if (r->ExceptionCode != expected_code ||
        (expected_code == EXCEPTION_ACCESS_VIOLATION &&
         (r->NumberParameters != 2 || r->ExceptionInformation[0] != expected_operation ||
          r->ExceptionInformation[1] != expected_address)) ||
        (expected_code != EXCEPTION_ACCESS_VIOLATION &&
         (r->ExceptionFlags != EXCEPTION_NONCONTINUABLE || r->NumberParameters != 1 ||
          r->ExceptionInformation[0] != expected_address))) {
        fprintf(stderr, "exception code=%08lx flags=%08lx count=%lu op=%llx addr=%llx\n",
                (unsigned long)r->ExceptionCode, (unsigned long)r->ExceptionFlags,
                (unsigned long)r->NumberParameters,
                (unsigned long long)r->ExceptionInformation[0],
                (unsigned long long)r->ExceptionInformation[1]);
        fail("unexpected exception payload");
    }
    return EXCEPTION_EXECUTE_HANDLER;
}
static NOINLINE void invoke(seh_action action)
{
    volatile ULONG_PTR guards[2] = {0x13579bdfu, 0x2468ace0u};
    __try { action(); ++returned; }
    __finally {
        ++finalizers;
        abnormal = AbnormalTermination() != 0;
        inner_guards = guards[0] == 0x13579bdfu && guards[1] == 0x2468ace0u;
    }
}
void NOINLINE seh_expect(seh_action action, DWORD code, ULONG_PTR operation, ULONG_PTR address)
{
    volatile ULONG_PTR before, after, guard = 0x55aa55aau;
    expected_code = code; expected_operation = operation; expected_address = address;
    filters = caught = finalizers = abnormal = inner_guards = returned = 0;
    READ_SP(before);
    __try { invoke(action); fail("action returned"); }
    __except(filter(GetExceptionInformation())) { ++caught; }
    READ_SP(after);
    if (before != after || guard != 0x55aa55aau || filters != 1 || caught != 1 ||
        finalizers != 1 || !abnormal || !inner_guards || returned)
        fail("unwind, finally, stack or guards");
}
