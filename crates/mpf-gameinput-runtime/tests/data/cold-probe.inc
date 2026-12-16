/* Each case is a new process: no gameinput export precedes DllGetClassObject. */
static const char *cold_case_name;
static volatile LONG cold_active;
static const uintptr_t cold_invalid_address = 0x12345000u;
static struct { ULONG_PTR before, value, after; } cold_output;
#define COLD_BEFORE ((ULONG_PTR)0x13579bdfu)
#define COLD_VALUE ((ULONG_PTR)0x2468ace0u)
#define COLD_AFTER ((ULONG_PTR)0x76543210u)
#define COLD_EXCEPTION_EXIT 76

static int cold_unchanged(void)
{
    return cold_output.before == COLD_BEFORE && cold_output.value == COLD_VALUE &&
        cold_output.after == COLD_AFTER;
}

static LONG WINAPI cold_exception(EXCEPTION_POINTERS *pointers)
{
    EXCEPTION_RECORD *record = pointers->ExceptionRecord;
    if (!cold_active) return EXCEPTION_CONTINUE_SEARCH;
    cold_active = 0;
    printf("cold case=%s outcome=exception code=%08lx params=%lu op=%lu fault=%08lx unchanged=%d\n",
           cold_case_name, (unsigned long)record->ExceptionCode,
           (unsigned long)record->NumberParameters,
           (unsigned long)(record->NumberParameters > 0 ? record->ExceptionInformation[0] : 0),
           (unsigned long)(record->NumberParameters > 1 ? record->ExceptionInformation[1] : 0),
           cold_unchanged());
    fflush(NULL);
    TerminateProcess(GetCurrentProcess(), COLD_EXCEPTION_EXIT);
    return EXCEPTION_CONTINUE_SEARCH;
}

static void cold_case(const char *path, const char *name)
{
    static const GUID clsid = {0x01234567, 0x89ab, 0xcdef, {1,2,3,4,5,6,7,8}};
    static const GUID riid = {0xfedcba98, 0x7654, 0x3210, {8,7,6,5,4,3,2,1}};
    const void *first = &clsid, *second = &riid;
    const void *invalid = (const void *)cold_invalid_address;
    MEMORY_BASIC_INFORMATION info;
    HMODULE module;
    FARPROC address;
    char actual[MAX_PATH];
    LONG result, delta = 0;
    DWORD error;
    if (strcmp(name, "valid") && strcmp(name, "clsid") && strcmp(name, "riid") && strcmp(name, "control"))
        die("invalid cold case");
    cold_case_name = name;
    cold_output.before = COLD_BEFORE; cold_output.value = COLD_VALUE; cold_output.after = COLD_AFTER;
    if (VirtualQuery(invalid, &info, sizeof(info)) != sizeof(info) || info.State != MEM_FREE ||
        (uintptr_t)info.BaseAddress > cold_invalid_address ||
        info.RegionSize < cold_invalid_address - (uintptr_t)info.BaseAddress + sizeof(GUID))
        die("cold pointer is not fully unmapped");
    module = LoadLibraryA(path);
    if (!module || !GetModuleFileNameA(module, actual, sizeof(actual))) die("cold load/path");
    fprintf(stderr, "loaded module: %s\n", actual);
    fflush(stderr);
    address = GetProcAddress(module, "DllGetClassObject");
    if (!address || !AddVectoredExceptionHandler(1, cold_exception)) die("cold lookup/handler");
    if (!strcmp(name, "clsid")) first = invalid;
    if (!strcmp(name, "riid")) second = invalid;
    SetLastError(0x12345678);
    if (!strcmp(name, "control")) {
        volatile unsigned char value;
        cold_active = 1;
        value = *(volatile const unsigned char *)invalid;
        (void)value;
        cold_active = 0;
        die("unmapped-pointer control unexpectedly returned");
    }
    cold_active = 1;
#ifdef _WIN64
    { class_fn fn; memcpy(&fn, &address, sizeof(fn)); result = fn((void *)first, (void *)second, &cold_output.value); }
#else
    { struct call_frame c = {0}; c.fn = address; c.arg[0] = (void *)first;
      c.arg[1] = (void *)second; c.arg[2] = &cold_output.value; c.count = 3;
      stack_call(&c); result = c.result; delta = c.delta; }
#endif
    error = GetLastError();
    cold_active = 0;
    printf("cold case=%s outcome=return hr=%08lx error=%08lx unchanged=%d stack=%ld\n",
           name, (unsigned long)(DWORD)result, (unsigned long)error, cold_unchanged(), (long)delta);
    if (!FreeLibrary(module)) die("cold FreeLibrary");
}
