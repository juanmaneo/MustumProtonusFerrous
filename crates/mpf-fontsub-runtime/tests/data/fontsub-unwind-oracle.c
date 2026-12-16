/* Actual caller-side SEH, not VEH/ExitProcess or longjmp. Compile with Clang's
 * Windows GNU headers and -fms-extensions, then link with matching MinGW GCC.
 * Every __except returns normally to its caller, in one reusable process.
 *
 * Clang 23.1.5: x86_64-w64-windows-gnu works directly. Its i686 GNU backend
 * leaves SEH table labels undefined, even for a minimal __try/__except. The
 * tested i686 workaround preprocesses with i686-w64-windows-gnu, then compiles
 * that .i file with i686-pc-windows-msvc (same Win32 C/stdcall ABI). Before the
 * MinGW link, objcopy --remove-section=.sxdata discards optional MS SafeSEH
 * linker metadata, which GNU ld otherwise places below the image base. Import
 * only _except_handler3 from msvcrt.dll via a tiny dlltool library, rather than
 * UCRT's private API set. All other CRT imports remain MinGW's normal defaults.
 * No SEH registration, scope table, unwind code or native DLL is patched.
 */
#include <windows.h>
#include <excpt.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#define STUB_CODE ((DWORD)0x80000100)
#define ARRAY_COUNT(a) (sizeof(a) / sizeof((a)[0]))
#define NOINLINE __declspec(noinline)
#ifdef _WIN64
#define READ_SP(value) __asm__ __volatile__("mov %%rsp, %0" : "=r"(value))
#else
#define READ_SP(value) __asm__ __volatile__("mov %%esp, %0" : "=r"(value))
#endif

/* Unknown signatures: no argument is read by a Wine stub, and it never returns.
 * In particular there is no invented i686 stdcall argument count/stack pop. */
typedef void (__cdecl *stub_function)(void);
typedef VOID (WINAPI *raise_function)(DWORD, DWORD, DWORD, const ULONG_PTR *);
typedef void *(__cdecl *alloc_function)(size_t);
typedef void *(__cdecl *realloc_function)(void *, size_t);
typedef void (__cdecl *free_function)(void *);
typedef ULONG (__cdecl *create_function)(const unsigned char *, ULONG, unsigned char **,
    ULONG *, ULONG *, unsigned short, unsigned short, unsigned short, unsigned short,
    unsigned short, unsigned short, const unsigned short *, unsigned short,
    alloc_function, realloc_function, free_function, void *);

struct stub_row { WORD ordinal; const char *name; };
static const struct stub_row stubs[] = {
    {2, "MergeFontPackage"}
};

struct observation {
    const char *expected;
    DWORD code, flags, parameters;
    ULONG_PTR information[2];
    unsigned int filters, caught, finally_calls, abnormal, continued;
    unsigned int inner_guards, stub_returned, inner_returned;
};

/* The filter uses process-owned state, not a captured parent-frame local: an
 * invalid DLL unwind table must produce a useful failure, not corrupt the
 * diagnostic's own expected-name pointer during exception search. */
static struct observation *active_observation;
static raise_function real_raise;
static unsigned int raise_calls;
static ULONG_PTR first_information[2];
static const char *retry_function;

static void fatal(const char *message)
{
    fprintf(stderr, "unwind failure: %s (last-error=%lu)\n", message, (unsigned long)GetLastError());
    fflush(NULL);
    ExitProcess(91);
}

static LONG WINAPI unhandled(EXCEPTION_POINTERS *pointers)
{
    fprintf(stderr, "unwind unhandled: code=%08lx flags=%08lx\n",
            (unsigned long)pointers->ExceptionRecord->ExceptionCode,
            (unsigned long)pointers->ExceptionRecord->ExceptionFlags);
    fatal("caller SEH did not catch the exception");
    return EXCEPTION_EXECUTE_HANDLER;
}

static int string_equals(ULONG_PTR address, const char *expected)
{
    SIZE_T i, length = strlen(expected) + 1;
    if (!address || length > 96) return 0;
    for (i = 0; i < length; ++i)
    {
        char value;
        SIZE_T copied = 0;
        if (address > UINTPTR_MAX - i ||
            !ReadProcessMemory(GetCurrentProcess(), (const void *)(address + i), &value, 1, &copied) ||
            copied != 1 || value != expected[i]) return 0;
    }
    return 1;
}

static void check_payload(DWORD code, DWORD flags, DWORD count,
                          const ULONG_PTR *information, const char *expected, const char *phase)
{
    int module_ok = count == 2 && string_equals(information[0], "fontsub.dll");
    int function_ok = count == 2 && string_equals(information[1], expected);
    if (code != STUB_CODE || flags != EXCEPTION_NONCONTINUABLE || count != 2 || !module_ok || !function_ok)
    {
        fprintf(stderr, "unwind payload: phase=%s expected=%s code=%08lx flags=%08lx parameters=%lu module=%d function=%d\n",
                phase, expected, (unsigned long)code, (unsigned long)flags,
                (unsigned long)count, module_ok, function_ok);
        fatal("incorrect exception code/flags/parameters/string pointers");
    }
}

static LONG catch_filter(EXCEPTION_POINTERS *pointers)
{
    struct observation *observation = active_observation;
    EXCEPTION_RECORD *record = pointers->ExceptionRecord;
    check_payload(record->ExceptionCode, record->ExceptionFlags, record->NumberParameters,
                  record->ExceptionInformation, observation->expected, "filter");
    if (++observation->filters != 1) fatal("duplicate caller filter");
    observation->code = record->ExceptionCode;
    observation->flags = record->ExceptionFlags;
    observation->parameters = record->NumberParameters;
    memcpy(observation->information, record->ExceptionInformation, sizeof(observation->information));
    return EXCEPTION_EXECUTE_HANDLER;
}

static NOINLINE void invoke_frame(stub_function function, struct observation *observation)
{
    volatile ULONG_PTR guards[4] = {0x13579bdfu, UINTPTR_MAX, 0x2468ace0u, 0};
    __try
    {
        function();
        observation->stub_returned = 1;
    }
    __finally
    {
        ++observation->finally_calls;
        observation->abnormal = AbnormalTermination() != 0;
        observation->inner_guards = guards[0] == 0x13579bdfu && guards[1] == UINTPTR_MAX &&
                                    guards[2] == 0x2468ace0u && guards[3] == 0;
    }
    observation->inner_returned = 1;
}

static NOINLINE void clobber_stack(void)
{
    volatile unsigned char bytes[2048];
    SIZE_T i;
    for (i = 0; i < sizeof(bytes); ++i) bytes[i] = (unsigned char)(i ^ 0xa5u);
}

static void check_persistent(const struct observation *observation)
{
    check_payload(observation->code, observation->flags, observation->parameters,
                  observation->information, observation->expected, "persistent");
}

static NOINLINE void catch_call(stub_function function, struct observation *observation,
                                create_function create)
{
    volatile ULONG_PTR guards[4] = {UINTPTR_MAX, 0x0badf00du, 0, 0x55aa55aau};
    /* Keep the saved SP in memory across the SEH landing pad, independent of
     * the compiler's nonvolatile-register allocation for __except locals. */
    volatile ULONG_PTR before, after;
    HANDLE event;
    active_observation = observation;
    READ_SP(before);
    __try
    {
        invoke_frame(function, observation);
        fatal("stub returned instead of raising");
    }
    __except(catch_filter(GetExceptionInformation()))
    {
        ++observation->caught;
    }
    /* Execution reaches here via the Windows SEH unwinder. Check both frames,
     * then overwrite retired stack frames before rereading the saved strings. */
    READ_SP(after);
    ++observation->continued;
    if (before != after || guards[0] != UINTPTR_MAX || guards[1] != 0x0badf00du ||
        guards[2] != 0 || guards[3] != 0x55aa55aau || observation->filters != 1 ||
        observation->caught != 1 || observation->finally_calls != 1 || !observation->abnormal ||
        !observation->inner_guards || observation->stub_returned || observation->inner_returned)
    {
        fprintf(stderr, "unwind state: expected=%s stack=%d outer_guards=%d observation=%d filters=%u caught=%u finally=%u abnormal=%u inner_guards=%u stub_returned=%u inner_returned=%u continued=%u\n",
                active_observation->expected, before == after,
                guards[0] == UINTPTR_MAX && guards[1] == 0x0badf00du && guards[2] == 0 && guards[3] == 0x55aa55aau,
                observation == active_observation, active_observation->filters, active_observation->caught,
                active_observation->finally_calls, active_observation->abnormal, active_observation->inner_guards,
                active_observation->stub_returned, active_observation->inner_returned, active_observation->continued);
        fatal("SEH failed to unwind, run finally, restore stack or preserve guards");
    }
    clobber_stack();
    check_persistent(observation);
    if (create(NULL, 0xffffffff, NULL, NULL, NULL, 0xffff, 0xffff, 1, 0xffff,
               0xffff, 0xffff, NULL, 0xffff, NULL, NULL, NULL, NULL) != 1000)
        fatal("DLL unusable after unwind");
    event = CreateEventA(NULL, TRUE, FALSE, NULL);
    if (!event || !SetEvent(event) || WaitForSingleObject(event, 0) != WAIT_OBJECT_0 || !CloseHandle(event))
        fatal("process unusable after unwind");
}

static NOINLINE void __cdecl local_control(void)
{
    ULONG_PTR information[2] = {(ULONG_PTR)"fontsub.dll", (ULONG_PTR)"positive-control"};
    RaiseException(STUB_CODE, EXCEPTION_NONCONTINUABLE, 2, information);
    fatal("local RaiseException returned");
}

/* This is a known OS ABI, not a guessed stub signature. Returning twice tests
 * the source's for (;;) RaiseException(...) retry loop without ever resuming a
 * raised noncontinuable exception. Only the third call raises a real exception. */
static NOINLINE VOID WINAPI retry_raise(DWORD code, DWORD flags, DWORD count,
                                        const ULONG_PTR *information)
{
    check_payload(code, flags, count, information, retry_function, "retry");
    ++raise_calls;
    if (raise_calls == 1) memcpy(first_information, information, sizeof(first_information));
    if (memcmp(first_information, information, sizeof(first_information))) fatal("retry changed string pointers");
    if (raise_calls <= 2) return;
    if (raise_calls != 3) fatal("unexpected RaiseException retry count");
    real_raise(code, flags, count, information);
    fatal("delegated RaiseException returned");
}

static ULONG_PTR *import_slot(HMODULE module, const char *wanted)
{
    BYTE *base = (BYTE *)module;
    IMAGE_DOS_HEADER *dos = (IMAGE_DOS_HEADER *)base;
    IMAGE_NT_HEADERS *nt = (IMAGE_NT_HEADERS *)(base + dos->e_lfanew);
    IMAGE_DATA_DIRECTORY data = nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT];
    DWORD size = nt->OptionalHeader.SizeOfImage;
    IMAGE_IMPORT_DESCRIPTOR *imports;
    SIZE_T i;
    ULONG_PTR *result = NULL;
    if (!data.VirtualAddress || data.VirtualAddress >= size || data.Size > size - data.VirtualAddress)
        fatal("invalid import directory");
    imports = (IMAGE_IMPORT_DESCRIPTOR *)(base + data.VirtualAddress);
    for (i = 0; i < data.Size / sizeof(*imports) && imports[i].Name; ++i)
    {
        DWORD offset = 0;
        if (!imports[i].OriginalFirstThunk) fatal("IAT observation requires import names");
        for (;;)
        {
            IMAGE_THUNK_DATA *name, *slot;
            DWORD name_rva = imports[i].OriginalFirstThunk + offset;
            DWORD slot_rva = imports[i].FirstThunk + offset;
            if (name_rva >= size || sizeof(*name) > size - name_rva ||
                slot_rva >= size || sizeof(*slot) > size - slot_rva) fatal("invalid import thunk");
            name = (IMAGE_THUNK_DATA *)(base + name_rva);
            slot = (IMAGE_THUNK_DATA *)(base + slot_rva);
            if (!name->u1.AddressOfData) break;
            if (!IMAGE_SNAP_BY_ORDINAL(name->u1.Ordinal))
            {
                ULONG_PTR rva = (ULONG_PTR)name->u1.AddressOfData;
                if (rva >= size || sizeof(WORD) + 1 > size - rva) fatal("invalid import name");
                if (string_equals((ULONG_PTR)(base + rva + sizeof(WORD)), wanted))
                {
                    if (result) fatal("ambiguous requested import");
                    result = &slot->u1.Function;
                }
            }
            offset += sizeof(*name);
        }
    }
    if (!result) fatal("requested import not observable");
    return result;
}

static void write_slot(ULONG_PTR *slot, ULONG_PTR value)
{
    DWORD old, ignored;
    if (!VirtualProtect(slot, sizeof(*slot), PAGE_READWRITE, &old)) fatal("unprotect IAT slot");
    *slot = value;
    if (!VirtualProtect(slot, sizeof(*slot), old, &ignored)) fatal("restore IAT protection");
}

/* These exceptions originate in foreign code called by CreateFontPackage.
 * State lives outside all unwound frames, including both guard regions. The
 * output-fault case deliberately probes a Win32 access violation, not C's
 * undefined null-pointer behavior, and is run only against the native DLL. */
#define FOREIGN_CODE ((DWORD)0xe0424653)
#define FOREIGN_MARKER ((ULONG_PTR)0x46534f31u)
#define DEST_SENTINEL ((unsigned char *)(UINT_PTR)0x1234)
#define LENGTH_SENTINEL ((ULONG)0x11223344u)
#define WRITTEN_SENTINEL ((ULONG)0x55667788u)
#define FOREIGN_SIZE 17u

enum foreign_stage { ALLOCATOR_EXCEPTION, MEMCPY_EXCEPTION, OUTPUT_FAULT };
static struct foreign_state {
    create_function create;
    enum foreign_stage stage;
    struct { ULONG_PTR before; unsigned char *value; ULONG_PTR after; } destination;
    ULONG length[3], written[3];
    unsigned char src[FOREIGN_SIZE], expected[FOREIGN_SIZE], buffer[FOREIGN_SIZE + 16];
    DWORD code, flags, parameters;
    ULONG_PTR information[2];
    unsigned int allocs, copies, filters, caught, finally_calls, abnormal, inner_guards;
    unsigned int returned, inner_returned, continued;
} foreign;

static void foreign_outputs(void)
{
    SIZE_T i;
    const unsigned char *dst = foreign.buffer + 8;
    if (foreign.destination.before != UINTPTR_MAX || foreign.destination.after != UINTPTR_MAX ||
        foreign.length[0] != 0xdeadbeefu || foreign.length[1] != LENGTH_SENTINEL ||
        foreign.length[2] != 0xdeadbeefu || foreign.written[0] != 0xdeadbeefu ||
        foreign.written[1] != WRITTEN_SENTINEL || foreign.written[2] != 0xdeadbeefu ||
        memcmp(foreign.src, foreign.expected, FOREIGN_SIZE)) fatal("foreign exception output/source guards");
    for (i = 0; i < sizeof(foreign.buffer); ++i)
    {
        unsigned char wanted = 0xcd;
        if (foreign.stage == OUTPUT_FAULT && i >= 8 && i < 8 + FOREIGN_SIZE)
            wanted = foreign.expected[i - 8];
        if (foreign.buffer[i] != wanted) fatal("foreign exception destination bytes/guards");
    }
    if (foreign.destination.value != (foreign.stage == ALLOCATOR_EXCEPTION ? DEST_SENTINEL : dst))
        fatal("foreign exception destination pointer store order");
}

static NOINLINE void raise_foreign(void)
{
    ULONG_PTR info = FOREIGN_MARKER;
    RaiseException(FOREIGN_CODE, 0, 1, &info);
    fatal("foreign RaiseException returned");
}

static NOINLINE void *__cdecl foreign_allocate(size_t size)
{
    ++foreign.allocs;
    if (foreign.allocs != 1 || size != FOREIGN_SIZE || foreign.destination.value != DEST_SENTINEL ||
        foreign.length[1] != LENGTH_SENTINEL || foreign.written[1] != WRITTEN_SENTINEL)
        fatal("foreign allocator arguments or pre-call output state");
    if (foreign.stage == ALLOCATOR_EXCEPTION) raise_foreign();
    return foreign.buffer + 8;
}

static NOINLINE void *__cdecl throwing_memcpy(void *destination, const void *source, size_t size)
{
    ++foreign.copies;
    if (foreign.stage != MEMCPY_EXCEPTION || foreign.copies != 1 || foreign.allocs != 1 ||
        destination != foreign.buffer + 8 || source != foreign.src || size != FOREIGN_SIZE)
        fatal("native memcpy IAT call arguments/count");
    foreign_outputs();
    raise_foreign();
    return NULL;
}

static LONG foreign_filter(EXCEPTION_POINTERS *pointers)
{
    EXCEPTION_RECORD *record = pointers->ExceptionRecord;
    if (++foreign.filters != 1 || record->ExceptionFlags != 0)
        fatal("foreign exception filter count/flags");
    if (foreign.stage == OUTPUT_FAULT)
    {
        if (record->ExceptionCode != EXCEPTION_ACCESS_VIOLATION || record->NumberParameters != 2 ||
            record->ExceptionInformation[0] != 1 || record->ExceptionInformation[1] != 0)
            fatal("native output-store fault code/write/address");
    }
    else if (record->ExceptionCode != FOREIGN_CODE || record->NumberParameters != 1 ||
             record->ExceptionInformation[0] != FOREIGN_MARKER)
        fatal("foreign exception code/parameter");
    foreign.code = record->ExceptionCode;
    foreign.flags = record->ExceptionFlags;
    foreign.parameters = record->NumberParameters;
    memcpy(foreign.information, record->ExceptionInformation,
           record->NumberParameters * sizeof(foreign.information[0]));
    foreign_outputs();
    return EXCEPTION_EXECUTE_HANDLER;
}

static NOINLINE void foreign_invoke_frame(void)
{
    volatile ULONG_PTR guards[4] = {0x13579bdfu, UINTPTR_MAX, 0, 0x2468ace0u};
    __try
    {
        foreign.create(foreign.src, FOREIGN_SIZE, &foreign.destination.value,
                       foreign.stage == OUTPUT_FAULT ? NULL : &foreign.length[1], &foreign.written[1],
                       0xffff, 0xffff, 0, 0xffff, 0xffff, 0xffff,
                       (const unsigned short *)(UINT_PTR)1, 0xffff,
                       foreign_allocate, NULL, NULL, (void *)(UINT_PTR)1);
        foreign.returned = 1;
    }
    __finally
    {
        ++foreign.finally_calls;
        foreign.abnormal = AbnormalTermination() != 0;
        foreign.inner_guards = guards[0] == 0x13579bdfu && guards[1] == UINTPTR_MAX &&
                               guards[2] == 0 && guards[3] == 0x2468ace0u;
    }
    foreign.inner_returned = 1;
}

static NOINLINE void foreign_catch(create_function create, enum foreign_stage stage, const char *mode)
{
    volatile ULONG_PTR guards[4] = {UINTPTR_MAX, 0x0badf00du, 0, 0x55aa55aau};
    volatile ULONG_PTR before, after;
    SIZE_T i;
    memset(&foreign, 0, sizeof(foreign));
    foreign.create = create;
    foreign.stage = stage;
    foreign.destination.before = foreign.destination.after = UINTPTR_MAX;
    foreign.destination.value = DEST_SENTINEL;
    foreign.length[0] = foreign.length[2] = foreign.written[0] = foreign.written[2] = 0xdeadbeefu;
    foreign.length[1] = LENGTH_SENTINEL;
    foreign.written[1] = WRITTEN_SENTINEL;
    for (i = 0; i < FOREIGN_SIZE; ++i) foreign.src[i] = (unsigned char)(i * 73u ^ 0xa5u);
    foreign.src[0] = 0;
    foreign.src[1] = 0xff;
    memcpy(foreign.expected, foreign.src, FOREIGN_SIZE);
    memset(foreign.buffer, 0xcd, sizeof(foreign.buffer));
    READ_SP(before);
    __try
    {
        foreign_invoke_frame();
        fatal("CreateFontPackage returned without propagating exception");
    }
    __except(foreign_filter(GetExceptionInformation()))
    {
        ++foreign.caught;
    }
    READ_SP(after);
    ++foreign.continued;
    if (before != after || guards[0] != UINTPTR_MAX || guards[1] != 0x0badf00du ||
        guards[2] != 0 || guards[3] != 0x55aa55aau || foreign.filters != 1 ||
        foreign.caught != 1 || foreign.finally_calls != 1 || !foreign.abnormal || !foreign.inner_guards ||
        foreign.returned || foreign.inner_returned || foreign.continued != 1 || foreign.allocs != 1 ||
        foreign.copies != (stage == MEMCPY_EXCEPTION ? 1u : 0u))
        fatal("foreign exception did not unwind/finally/restore stack/guards");
    clobber_stack();
    foreign_outputs();
    if (foreign.code != (stage == OUTPUT_FAULT ? EXCEPTION_ACCESS_VIOLATION : FOREIGN_CODE) ||
        foreign.flags != 0 || foreign.parameters != (stage == OUTPUT_FAULT ? 2u : 1u) ||
        (stage == OUTPUT_FAULT ? (foreign.information[0] != 1 || foreign.information[1] != 0) :
                                foreign.information[0] != FOREIGN_MARKER))
        fatal("foreign exception persistent payload");
    if (create(NULL, 0xffffffff, NULL, NULL, NULL, 0xffff, 0xffff, 1, 0xffff,
               0xffff, 0xffff, NULL, 0xffff, NULL, NULL, NULL, NULL) != 1000)
        fatal("DLL unusable after foreign unwind");
    if (stage == ALLOCATOR_EXCEPTION)
        printf("create-unwind via=%s stage=allocator code=e0424653 caught=1 finally=1 abnormal=1 continued=1 stack=1 dest=untouched lengths=untouched buffer=untouched alloc=1 usable=1\n", mode);
    else if (stage == MEMCPY_EXCEPTION)
        printf("create-unwind via=%s stage=memcpy-native code=e0424653 caught=1 finally=1 abnormal=1 continued=1 stack=1 dest=stored lengths=untouched buffer=untouched alloc=1 hook=1 usable=1\n", mode);
    else
        printf("create-unwind via=%s stage=length-fault-native code=c0000005 write=1 address=null caught=1 finally=1 abnormal=1 continued=1 stack=1 dest=stored length_ptr=null written=untouched buffer=copied alloc=1 usable=1\n", mode);
    fflush(stdout);
}

int main(int argc, char **argv)
{
    HMODULE module;
    char actual[MAX_PATH];
    DWORD length;
    FARPROC proc;
    create_function create;
    struct observation observations[5];
    ULONG_PTR *slot, original;
    SIZE_T i, j, k, used = 0;
    int native;
    static const char *modes[] = {"name", "ordinal"};
    SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX);
    SetUnhandledExceptionFilter(unhandled);
    if (argc != 2 || strlen(argv[1]) < 3 || argv[1][1] != ':' || argv[1][2] != '\\' || strchr(argv[1], '"'))
        fatal("usage: unwind probe absolute-DLL-path");
    if (!_stricmp(argv[1], "C:\\windows\\system32\\fontsub.dll") ||
        !_stricmp(argv[1], "C:\\windows\\syswow64\\fontsub.dll")) native = 0;
    else if ((argv[1][0] == 'Z' || argv[1][0] == 'z') && argv[1][1] == ':') native = 1;
    else fatal("cannot distinguish Wine builtin from native snapshot path");
    module = LoadLibraryA(argv[1]);
    if (!module) fatal("LoadLibraryA");
    length = GetModuleFileNameA(module, actual, sizeof(actual));
    if (!length || length >= sizeof(actual) || _stricmp(actual, argv[1])) fatal("loaded wrong DLL or truncated path");
    fprintf(stderr, "loaded unwind module: %s\n", actual);
    fflush(stderr);
    proc = GetProcAddress(module, "CreateFontPackage");
    if (!proc || sizeof(proc) != sizeof(create)) fatal("CreateFontPackage lookup");
    memcpy(&create, &proc, sizeof(create));
    memset(observations, 0, sizeof(observations));
    observations[used].expected = "positive-control";
    catch_call(local_control, &observations[used++], create);
    printf("unwind control=local caught=1 finally=1 abnormal=1 continued=1 stack=1 persistent=1 usable=1\n");
    slot = import_slot(module, "RaiseException");
    original = *slot;
    if (sizeof(real_raise) != sizeof(original)) fatal("RaiseException pointer size");
    memcpy(&real_raise, &original, sizeof(real_raise));
    for (i = 0; i < ARRAY_COUNT(stubs); ++i)
        for (j = 0; j < ARRAY_COUNT(modes); ++j)
            for (k = 0; k < 2; ++k)
            {
                stub_function function;
                struct observation *observation = &observations[used++];
                observation->expected = stubs[i].name;
                proc = GetProcAddress(module, j == 0 ? stubs[i].name : MAKEINTRESOURCEA(stubs[i].ordinal));
                if (!proc || sizeof(function) != sizeof(proc)) fatal("stub lookup");
                memcpy(&function, &proc, sizeof(function));
                raise_calls = 0;
                retry_function = stubs[i].name;
                if (k) write_slot(slot, (ULONG_PTR)retry_raise);
                catch_call(function, observation, create);
                if (k) write_slot(slot, original);
                if (raise_calls != (k ? 3u : 0u)) fatal("retry hook call count");
                printf("unwind ordinal=%u via=%s retry=%u hook_calls=%u code=%08lx flags=%08lx parameters=%lu module=fontsub.dll function=%s caught=1 finally=1 abnormal=1 continued=1 stack=1 persistent=1 usable=1\n",
                       (unsigned int)stubs[i].ordinal, modes[j], k ? 2u : 0u, raise_calls,
                       (unsigned long)observation->code, (unsigned long)observation->flags,
                       (unsigned long)observation->parameters, stubs[i].name);
                fflush(stdout);
            }
    if (used != ARRAY_COUNT(observations) || *slot != original) fatal("incomplete unwind cases or un-restored IAT");
    clobber_stack();
    for (i = 0; i < used; ++i) check_persistent(&observations[i]);
    for (i = 0; i < ARRAY_COUNT(modes); ++i)
    {
        ULONG_PTR *memcpy_slot = NULL, memcpy_original = 0;
        proc = GetProcAddress(module, i ? MAKEINTRESOURCEA(1) : "CreateFontPackage");
        if (!proc || sizeof(proc) != sizeof(create)) fatal("CreateFontPackage lookup for foreign unwind");
        memcpy(&create, &proc, sizeof(create));
        foreign_catch(create, ALLOCATOR_EXCEPTION, modes[i]);
        if (native)
        {
            memcpy_slot = import_slot(module, "memcpy");
            memcpy_original = *memcpy_slot;
            write_slot(memcpy_slot, (ULONG_PTR)throwing_memcpy);
            foreign_catch(create, MEMCPY_EXCEPTION, modes[i]);
            write_slot(memcpy_slot, memcpy_original);
            if (*memcpy_slot != memcpy_original) fatal("memcpy IAT not restored");
            foreign_catch(create, OUTPUT_FAULT, modes[i]);
        }
    }
    if (!FreeLibrary(module)) fatal("FreeLibrary after all catches");
    /* Legacy counters describe the five control/Merge catches; the two common
     * allocator and four native-only catches are reported in their own rows. */
    printf("unwind complete catches=5 stubs=4 retry=2 controls=1 persisted=5 usable=5\n");
    return 0;
}
