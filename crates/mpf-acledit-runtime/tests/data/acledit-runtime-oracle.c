/* Live ABI oracle, loaded dynamically: never link this probe with acledit.
 * Reference: Wine 11.22 dlls/acledit/{acledit.spec,main.c}, and
 * https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/libs/winecrt0/stub.c
 * PRIVATE is import-library policy, not a PE flag; the Rust driver audits .defs.
 */
#include <windows.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define STUB_CODE ((DWORD)0x80000100)
#define STUB_EXIT 81
#define CONTROL_EXIT 82
#define BAD_POINTER_EXIT 83
#define RETURN_EXIT 84
#define TIMEOUT_EXIT 85
#define FAILURE_EXIT 90
#define CHILD_WAIT_MS 8000
#define ARRAY_COUNT(a) (sizeof(a) / sizeof((a)[0]))

struct export_row { WORD ordinal; const char *name; int stub; };
static const struct export_row exports[] = {
    {1, "EditAuditInfo", 1},
    {2, "EditOwnerInfo", 1},
    {3, "EditPermissionInfo", 1},
    {4, "FMExtensionProcW", 0},
    {5, "DllMain", 0},
    {6, "SedDiscretionaryAclEditor", 1},
    {7, "SedSystemAclEditor", 1},
    {8, "SedTakeOwnership", 1}
};

static const struct export_row *expected_stub;
static const char *lookup_mode;
static int control_mode;
static volatile LONG handling_exception;
static DWORD disable_calls;
static HINSTANCE disable_instance;
static BOOL disable_result;

static void fatal(const char *message)
{
    fprintf(stderr, "setup/probe failure: %s (last-error=%lu)\n", message,
            (unsigned long)GetLastError());
    fflush(NULL);
    ExitProcess(FAILURE_EXIT);
}

/* Read, don't dereference, exception-supplied pointers. Even a bogus pointer must
 * yield a bounded failure, not recursively fault inside our exception handler. */
static int read_string(ULONG_PTR address, char *buffer, SIZE_T capacity)
{
    SIZE_T i;
    if (!address) return 0;
    for (i = 0; i < capacity; ++i)
    {
        SIZE_T copied = 0;
        if (address > UINTPTR_MAX - i ||
            !ReadProcessMemory(GetCurrentProcess(), (const void *)(address + i),
                               &buffer[i], 1, &copied) || copied != 1) return 0;
        if (!buffer[i]) return 1;
    }
    return 0;
}

static LONG WINAPI exception_filter(EXCEPTION_POINTERS *pointers)
{
    EXCEPTION_RECORD *record = pointers->ExceptionRecord;
    char module[64], function[96];
    int readable;
    if (InterlockedExchange(&handling_exception, 1))
    {
        TerminateProcess(GetCurrentProcess(), FAILURE_EXIT);
        return EXCEPTION_EXECUTE_HANDLER;
    }
    readable = record->NumberParameters == 2 &&
        read_string(record->ExceptionInformation[0], module, sizeof(module)) &&
        read_string(record->ExceptionInformation[1], function, sizeof(function));
    if (control_mode == 2 && record->ExceptionCode == STUB_CODE &&
        record->ExceptionFlags == EXCEPTION_NONCONTINUABLE &&
        record->NumberParameters == 2 && !readable)
    {
        fprintf(stderr, "expected rejection: invalid exception string pointer\n");
        printf("control kind=bad-pointer rejected=1\n");
        fflush(NULL);
        ExitProcess(BAD_POINTER_EXIT);
    }
    if (record->ExceptionCode != STUB_CODE ||
        record->ExceptionFlags != EXCEPTION_NONCONTINUABLE ||
        record->NumberParameters != 2 || !readable ||
        strcmp(module, "acledit.dll") ||
        (!expected_stub && control_mode != 1) ||
        strcmp(function, expected_stub ? expected_stub->name : "positive-control"))
    {
        fprintf(stderr, "exception failure: code=%08lx flags=%08lx parameters=%lu readable=%d\n",
                (unsigned long)record->ExceptionCode, (unsigned long)record->ExceptionFlags,
                (unsigned long)record->NumberParameters, readable);
        fatal("unexpected exception or incorrect stub payload");
    }
    if (control_mode == 1)
        printf("control kind=valid code=%08lx flags=%08lx parameters=2 module=%s function=%s pointers=readable\n",
               (unsigned long)record->ExceptionCode, (unsigned long)record->ExceptionFlags,
               module, function);
    else
        printf("stub ordinal=%u via=%s code=%08lx flags=%08lx parameters=2 module=%s function=%s pointers=readable\n",
               (unsigned int)expected_stub->ordinal, lookup_mode,
               (unsigned long)record->ExceptionCode, (unsigned long)record->ExceptionFlags,
               module, function);
    fflush(NULL);
    /* Never EXCEPTION_CONTINUE_EXECUTION: this exception is noncontinuable. */
    ExitProcess(control_mode == 1 ? CONTROL_EXIT : STUB_EXIT);
    return EXCEPTION_EXECUTE_HANDLER;
}

static void install_veh(void)
{
    if (!AddVectoredExceptionHandler(1, exception_filter)) fatal("install VEH");
}

static HMODULE load_module(const char *path)
{
    char actual[MAX_PATH];
    DWORD length;
    HMODULE module;
    if (strlen(path) < 3 || path[1] != ':' || path[2] != '\\' || strchr(path, '"'))
        fatal("DLL path must be absolute and unambiguous");
    module = LoadLibraryA(path);
    if (!module) fatal("LoadLibraryA");
    length = GetModuleFileNameA(module, actual, sizeof(actual));
    if (!length || length >= sizeof(actual)) fatal("loaded module path truncated");
    fprintf(stderr, "loaded module: %s\n", actual);
    fflush(stderr);
    if (_stricmp(path, actual)) fatal("loaded module is not the requested DLL");
    return module;
}

static IMAGE_NT_HEADERS *image_headers(HMODULE module)
{
    BYTE *base = (BYTE *)module;
    IMAGE_DOS_HEADER *dos = (IMAGE_DOS_HEADER *)base;
    IMAGE_NT_HEADERS *nt;
    if (dos->e_magic != IMAGE_DOS_SIGNATURE || dos->e_lfanew < 0 || dos->e_lfanew > 0x100000)
        fatal("invalid loaded DOS header");
    nt = (IMAGE_NT_HEADERS *)(base + dos->e_lfanew);
    if (nt->Signature != IMAGE_NT_SIGNATURE) fatal("invalid loaded PE header");
#ifdef _WIN64
    if (nt->FileHeader.Machine != IMAGE_FILE_MACHINE_AMD64 ||
        nt->OptionalHeader.Magic != IMAGE_NT_OPTIONAL_HDR64_MAGIC)
#else
    if (nt->FileHeader.Machine != IMAGE_FILE_MACHINE_I386 ||
        nt->OptionalHeader.Magic != IMAGE_NT_OPTIONAL_HDR32_MAGIC)
#endif
        fatal("loaded DLL architecture does not match probe");
    return nt;
}

static void *image_rva(HMODULE module, DWORD rva, SIZE_T bytes)
{
    DWORD size = image_headers(module)->OptionalHeader.SizeOfImage;
    if (!rva || rva >= size || bytes > size - rva) fatal("RVA outside loaded image");
    return (BYTE *)module + rva;
}

static void audit_exports(HMODULE module)
{
    IMAGE_DATA_DIRECTORY data = image_headers(module)->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_EXPORT];
    IMAGE_EXPORT_DIRECTORY *table = image_rva(module, data.VirtualAddress, sizeof(*table));
    DWORD *names, *functions;
    WORD *ordinals;
    SIZE_T i;
    unsigned int seen = 0;
    static const char *missing[] = {
        "fmextensionprocw", "dllmain", "FMExtensionProcW@12", "_FMExtensionProcW@12",
        "DllMain@12", "_DllMain@12", "EditAuditInfo@0", "NoSuchExport"
    };
    static const WORD missing_ordinals[] = {0, 9, 65535};
    if (table->Base != 1 || table->NumberOfFunctions != 8 || table->NumberOfNames != 8)
        fatal("expected exactly eight named exports, ordinals 1..8");
    names = image_rva(module, table->AddressOfNames, 8 * sizeof(*names));
    functions = image_rva(module, table->AddressOfFunctions, 8 * sizeof(*functions));
    ordinals = image_rva(module, table->AddressOfNameOrdinals, 8 * sizeof(*ordinals));
    for (i = 0; i < ARRAY_COUNT(exports); ++i)
    {
        char name[96];
        WORD index = ordinals[i];
        if (index >= 8 || !read_string((ULONG_PTR)image_rva(module, names[i], 1), name, sizeof(name)) ||
            strcmp(name, exports[index].name) || (seen & (1u << index)))
            fatal("unexpected PE export name or ordinal");
        seen |= 1u << index;
        if (!functions[index] || (functions[index] >= data.VirtualAddress &&
            functions[index] - data.VirtualAddress < data.Size)) fatal("export hole or forwarder");
        image_rva(module, functions[index], 1);
    }
    if (seen != 255) fatal("incomplete PE export table");
    printf("pe base=1 functions=8 names=8 forwarders=0\n");
    for (i = 0; i < ARRAY_COUNT(exports); ++i)
    {
        FARPROC named = GetProcAddress(module, exports[i].name);
        FARPROC ordinal = GetProcAddress(module, MAKEINTRESOURCEA(exports[i].ordinal));
        if (!named || named != ordinal || (ULONG_PTR)named != (ULONG_PTR)module + functions[i])
            fatal("name, ordinal and export RVA disagree");
        printf("export ordinal=%u name=%s named=1 ordinal_present=1 same=1\n",
               (unsigned int)exports[i].ordinal, exports[i].name);
    }
    for (i = 0; i < ARRAY_COUNT(missing); ++i)
    {
        if (GetProcAddress(module, missing[i])) fatal("unexpected alias export");
        printf("missing name=%s absent=1\n", missing[i]);
    }
    for (i = 0; i < ARRAY_COUNT(missing_ordinals); ++i)
    {
        if (GetProcAddress(module, MAKEINTRESOURCEA(missing_ordinals[i]))) fatal("unexpected ordinal");
        printf("missing ordinal=%u absent=1\n", (unsigned int)missing_ordinals[i]);
    }
}

static void probe_fm(HMODULE module)
{
    typedef LONG (WINAPI *fm_function)(HWND, WPARAM, LPARAM);
    FARPROC proc = GetProcAddress(module, "FMExtensionProcW");
    fm_function function;
    const UINT_PTR high = (UINT_PTR)1 << (sizeof(UINT_PTR) * 8 - 1);
    const UINT_PTR args[][3] = {
        {0, 0, 0}, {1, 0, 0}, {0, 1, 0}, {0, 0, 1},
        {UINTPTR_MAX, UINTPTR_MAX, UINTPTR_MAX},
        {high, high, high}, {high - 1, high - 1, high - 1},
        {0x7fffffff, 0x80000000u, 0xffffffffu},
        {UINTPTR_MAX, 0, high}, {1, UINTPTR_MAX, high - 1},
        {high, 1, UINTPTR_MAX}, {0, UINTPTR_MAX, 0}
    };
    SIZE_T i;
    if (!proc || sizeof(function) != sizeof(proc)) fatal("FMExtensionProcW missing");
    memcpy(&function, &proc, sizeof(function));
    for (i = 0; i < ARRAY_COUNT(args); ++i)
    {
        LONG result = function((HWND)args[i][0], (WPARAM)args[i][1], (LPARAM)args[i][2]);
        printf("fm case=%u hwnd=%016llx event=%016llx lparam=%016llx result=%ld\n",
               (unsigned int)i, (unsigned long long)args[i][0],
               (unsigned long long)args[i][1], (unsigned long long)args[i][2], (long)result);
        if (result != 0) fatal("FMExtensionProcW did not return zero");
    }
}

static BOOL WINAPI record_disable(HMODULE instance)
{
    ++disable_calls;
    disable_instance = instance;
    return disable_result;
}

static ULONG_PTR *disable_slot(HMODULE module)
{
    IMAGE_DATA_DIRECTORY data = image_headers(module)->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT];
    IMAGE_IMPORT_DESCRIPTOR *imports = image_rva(module, data.VirtualAddress, data.Size);
    SIZE_T i;
    ULONG_PTR *result = NULL;
    for (i = 0; i < data.Size / sizeof(*imports) && imports[i].Name; ++i)
    {
        DWORD offset = 0;
        if (!imports[i].OriginalFirstThunk) fatal("IAT observation requires import names");
        for (;;)
        {
            IMAGE_THUNK_DATA *name = image_rva(module, imports[i].OriginalFirstThunk + offset, sizeof(*name));
            IMAGE_THUNK_DATA *slot = image_rva(module, imports[i].FirstThunk + offset, sizeof(*slot));
            char text[128];
            if (!name->u1.AddressOfData) break;
            if (!IMAGE_SNAP_BY_ORDINAL(name->u1.Ordinal))
            {
                IMAGE_IMPORT_BY_NAME *entry = image_rva(module, (DWORD)name->u1.AddressOfData, sizeof(WORD) + 1);
                if (!read_string((ULONG_PTR)entry->Name, text, sizeof(text))) fatal("unreadable import name");
                if (!strcmp(text, "DisableThreadLibraryCalls"))
                {
                    if (result) fatal("ambiguous DisableThreadLibraryCalls import");
                    result = &slot->u1.Function;
                }
            }
            offset += sizeof(*name);
        }
    }
    if (!result) fatal("DisableThreadLibraryCalls IAT slot not observable");
    return result;
}

static void write_slot(ULONG_PTR *slot, ULONG_PTR value)
{
    DWORD old, ignored;
    if (!VirtualProtect(slot, sizeof(*slot), PAGE_READWRITE, &old)) fatal("unprotect IAT");
    *slot = value;
    if (!VirtualProtect(slot, sizeof(*slot), old, &ignored)) fatal("restore IAT protection");
}

static void probe_dllmain(HMODULE module)
{
    typedef BOOL (WINAPI *entry_function)(HINSTANCE, DWORD, void *);
    static const DWORD reasons[] = {0, 1, 2, 3, 4, 0x7fffffff, 0x80000000u, 0xffffffffu};
    FARPROC proc = GetProcAddress(module, "DllMain");
    entry_function function;
    ULONG_PTR *slot = disable_slot(module), original = *slot;
    SIZE_T i, j;
    if (!proc || sizeof(function) != sizeof(proc)) fatal("private DllMain export missing");
    memcpy(&function, &proc, sizeof(function));
    /* A reversible import hook observes the call, argument and ignored BOOL
     * result, without relying on undocumented loader flags or thread races. */
    write_slot(slot, (ULONG_PTR)record_disable);
    for (i = 0; i < ARRAY_COUNT(reasons); ++i)
        for (j = 0; j < 3; ++j)
        {
            HINSTANCE instance = j == 0 ? module : (HINSTANCE)(UINT_PTR)(j == 1 ? 0 : UINTPTR_MAX);
            void *reserved = (void *)(UINT_PTR)(j == 0 ? 0 : j == 1 ? 1 : UINTPTR_MAX);
            BOOL result;
            disable_calls = 0;
            disable_instance = NULL;
            disable_result = j == 1 ? TRUE : FALSE;
            result = function(instance, reasons[i], reserved);
            if (result != TRUE || disable_calls != (reasons[i] == DLL_PROCESS_ATTACH ? 1u : 0u) ||
                (disable_calls && disable_instance != instance)) fatal("DllMain result or DisableThreadLibraryCalls effect");
            printf("dllmain reason=%08lx args=%u result=%d disable=%lu instance=1 hook_return=%d\n",
                   (unsigned long)reasons[i], (unsigned int)j, result,
                   (unsigned long)disable_calls, disable_result);
        }
    write_slot(slot, original);
}

/* The unknown stub signatures are deliberately not guessed. A no-argument call
 * is safe here only because these Wine/Rust stubs raise before using arguments
 * and never return (there is no i686 stdcall stack-pop to account for). */
typedef void (WINAPI *noarg_function)(void);

static void unexpected_return(void)
{
    if (control_mode == 3)
    {
        fprintf(stderr, "expected rejection: never-returning call returned\n");
        fflush(NULL);
        ExitProcess(RETURN_EXIT);
    }
    fatal("never-returning stub returned");
}

static void WINAPI returning_control(void) { }

static void call_never_returning(noarg_function function)
{
    function();
    unexpected_return();
}

static void control_child(int mode)
{
    ULONG_PTR information[2] = {(ULONG_PTR)"acledit.dll", (ULONG_PTR)"positive-control"};
    control_mode = mode;
    install_veh();
    if (mode == 3) call_never_returning(returning_control);
    if (mode == 4)
    {
        Sleep(INFINITE);
        fatal("timeout control woke unexpectedly");
    }
    if (mode == 2)
    {
        EXCEPTION_RECORD record;
        EXCEPTION_POINTERS pointers;
        /* Wine's RaiseException diagnostics read stub strings before VEH
         * dispatch. Deliver only this malformed control directly to our filter
         * so it tests our pointer validation, not Wine's diagnostic printer. */
        memset(&record, 0, sizeof(record));
        record.ExceptionCode = STUB_CODE;
        record.ExceptionFlags = EXCEPTION_NONCONTINUABLE;
        record.NumberParameters = 2;
        record.ExceptionInformation[0] = 1;
        record.ExceptionInformation[1] = information[1];
        pointers.ExceptionRecord = &record;
        pointers.ContextRecord = NULL;
        exception_filter(&pointers);
        fatal("malformed control filter returned");
    }
    RaiseException(STUB_CODE, EXCEPTION_NONCONTINUABLE, 2, information);
    unexpected_return();
}

static void stub_child(HMODULE module, const char *ordinal_text, const char *mode)
{
    char *end;
    unsigned long ordinal = strtoul(ordinal_text, &end, 10);
    FARPROC proc;
    noarg_function function;
    if (*end || ordinal < 1 || ordinal > 8 || !exports[ordinal - 1].stub ||
        (strcmp(mode, "name") && strcmp(mode, "ordinal"))) fatal("invalid child arguments");
    expected_stub = &exports[ordinal - 1];
    lookup_mode = mode;
    proc = GetProcAddress(module, !strcmp(mode, "name") ? expected_stub->name : MAKEINTRESOURCEA(ordinal));
    if (!proc || sizeof(function) != sizeof(proc)) fatal("child stub export missing");
    memcpy(&function, &proc, sizeof(function));
    install_veh();
    call_never_returning(function);
}

static void run_child(const char *dll, const char *arguments, const char *kind,
                      DWORD expected_exit, int expect_timeout)
{
    char executable[MAX_PATH], command[3 * MAX_PATH];
    STARTUPINFOA startup;
    PROCESS_INFORMATION process;
    DWORD length, wait, code;
    int timed_out;
    length = GetModuleFileNameA(NULL, executable, sizeof(executable));
    if (!length || length >= sizeof(executable) || strchr(executable, '"')) fatal("probe executable path");
    if (snprintf(command, sizeof(command), "\"%s\" \"%s\" %s", executable, dll, arguments) >= (int)sizeof(command))
        fatal("child command line too long");
    memset(&startup, 0, sizeof(startup));
    memset(&process, 0, sizeof(process));
    startup.cb = sizeof(startup);
    startup.dwFlags = STARTF_USESTDHANDLES;
    startup.hStdInput = GetStdHandle(STD_INPUT_HANDLE);
    startup.hStdOutput = GetStdHandle(STD_OUTPUT_HANDLE);
    startup.hStdError = GetStdHandle(STD_ERROR_HANDLE);
    fflush(NULL);
    if (!CreateProcessA(executable, command, NULL, NULL, TRUE, CREATE_NO_WINDOW,
                        NULL, NULL, &startup, &process)) fatal("CreateProcessA child");
    CloseHandle(process.hThread);
    wait = WaitForSingleObject(process.hProcess, expect_timeout ? 500 : CHILD_WAIT_MS);
    timed_out = wait == WAIT_TIMEOUT;
    if (wait != WAIT_OBJECT_0)
    {
        if (!TerminateProcess(process.hProcess, TIMEOUT_EXIT) ||
            WaitForSingleObject(process.hProcess, 2000) != WAIT_OBJECT_0)
        {
            CloseHandle(process.hProcess);
            fatal("terminate/wait child");
        }
    }
    if (!GetExitCodeProcess(process.hProcess, &code))
    {
        CloseHandle(process.hProcess);
        fatal("child exit code");
    }
    CloseHandle(process.hProcess);
    if (timed_out != expect_timeout || code != expected_exit || wait == WAIT_FAILED)
    {
        fprintf(stderr, "child failure: kind=%s exit=%lu wait=%lu timeout=%d\n", kind,
                (unsigned long)code, (unsigned long)wait, timed_out);
        fatal("child did not produce the required outcome");
    }
    printf("child kind=%s exit=%lu timeout=%d\n", kind, (unsigned long)code, timed_out);
}

int main(int argc, char **argv)
{
    HMODULE module;
    SIZE_T i, j;
    static const char *modes[] = {"name", "ordinal"};
    SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX);
    SetUnhandledExceptionFilter(exception_filter);
    if (argc < 2) fatal("usage: probe absolute-DLL-path [child arguments]");
    if (argc == 3)
    {
        if (!strcmp(argv[2], "--control-valid")) control_child(1);
        else if (!strcmp(argv[2], "--control-bad-pointer")) control_child(2);
        else if (!strcmp(argv[2], "--control-return")) control_child(3);
        else if (!strcmp(argv[2], "--control-timeout")) control_child(4);
        else fatal("unknown control");
        fatal("control child returned");
    }
    module = load_module(argv[1]);
    if (argc == 5 && !strcmp(argv[2], "--stub"))
    {
        stub_child(module, argv[3], argv[4]);
        fatal("stub child returned");
    }
    if (argc != 2) fatal("unexpected arguments");
    audit_exports(module);
    probe_fm(module);
    probe_dllmain(module);
    for (i = 0; i < ARRAY_COUNT(exports); ++i)
        if (exports[i].stub)
            for (j = 0; j < ARRAY_COUNT(modes); ++j)
            {
                char arguments[96], kind[96];
                snprintf(arguments, sizeof(arguments), "--stub %u %s", (unsigned int)exports[i].ordinal, modes[j]);
                snprintf(kind, sizeof(kind), "stub-%u-%s", (unsigned int)exports[i].ordinal, modes[j]);
                run_child(argv[1], arguments, kind, STUB_EXIT, 0);
            }
    run_child(argv[1], "--control-valid", "control-valid", CONTROL_EXIT, 0);
    run_child(argv[1], "--control-bad-pointer", "control-bad-pointer", BAD_POINTER_EXIT, 0);
    run_child(argv[1], "--control-return", "control-return", RETURN_EXIT, 0);
    run_child(argv[1], "--control-timeout", "control-timeout", TIMEOUT_EXIT, 1);
    if (!FreeLibrary(module)) fatal("FreeLibrary");
    printf("complete exports=8 fm=12 dllmain=24 stubs=12 controls=4\n");
    return 0;
}
