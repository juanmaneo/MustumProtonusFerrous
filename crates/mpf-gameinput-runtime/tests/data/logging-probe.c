/* Disposable process per case; caller SEH catches and unwinds real faults. */
#include <windows.h>
#include <excpt.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#ifdef _WIN64
#define READ_SP(value) __asm__ __volatile__("mov %%rsp, %0" : "=r"(value))
#else
#define READ_SP(value) __asm__ __volatile__("mov %%esp, %0" : "=r"(value))
#endif
#define NOINLINE __declspec(noinline)
typedef HRESULT (WINAPI *class_fn)(const void *, const void *, void **);
typedef HRESULT (WINAPI *create_fn)(void **);

static const GUID valid_clsid = {0x01234567, 0x89ab, 0xcdef, {1,2,3,4,5,6,7,8}};
static const GUID valid_riid = {0xfedcba98, 0x7654, 0x3210, {8,7,6,5,4,3,2,1}};
static const uintptr_t bad_clsid = 0x12345000u, bad_riid = 0x23456000u;
static class_fn class_object;
static create_fn create;
static ULONG_PTR *guard;
static DWORD ex_code, ex_flags, ex_count, ex_error;
static ULONG_PTR ex_operation, ex_address;

static void fatal(const char *s)
{
    fprintf(stderr, "probe failure: %s last-error=%lu\n", s, (unsigned long)GetLastError());
    fflush(NULL);
    ExitProcess(90);
}

static LONG filter(EXCEPTION_POINTERS *p)
{
    EXCEPTION_RECORD *r = p->ExceptionRecord;
    ex_error = GetLastError();
    ex_code = r->ExceptionCode; ex_flags = r->ExceptionFlags; ex_count = r->NumberParameters;
    ex_operation = ex_count > 0 ? r->ExceptionInformation[0] : ~(ULONG_PTR)0;
    ex_address = ex_count > 1 ? r->ExceptionInformation[1] : ~(ULONG_PTR)0;
    return EXCEPTION_EXECUTE_HANDLER;
}

static void ensure_unmapped(uintptr_t addr)
{
    MEMORY_BASIC_INFORMATION info;
    if (VirtualQuery((void *)addr, &info, sizeof(info)) != sizeof(info) || info.State != MEM_FREE ||
        (uintptr_t)info.BaseAddress > addr ||
        info.RegionSize < addr - (uintptr_t)info.BaseAddress + sizeof(GUID)) fatal("unmapped GUID range");
}

static NOINLINE void control_fault(void)
{
    volatile unsigned char value = *(volatile const unsigned char *)bad_clsid;
    (void)value;
}

static NOINLINE void invoke(const char *scenario, unsigned step, unsigned kind,
                            const void *clsid, const void *riid)
{
    volatile ULONG_PTR before, after;
    volatile LONG result = 0;
    volatile DWORD error = 0;
    volatile int caught = 0;
    guard[0] = 0x13579bdfu; guard[1] = 0x2468ace0u; guard[2] = 0x76543210u;
    ex_code = ex_flags = ex_count = ex_error = 0; ex_operation = ex_address = 0;
    fprintf(stderr, "probe-step %s %u begin\n", scenario, step);
    fflush(stderr);
    SetLastError(0x12345678u);
    READ_SP(before);
    __try {
        if (kind == 0) result = class_object(clsid, riid, (void **)&guard[1]);
        else if (kind == 1) result = create((void **)&guard[1]);
        else control_fault();
        error = GetLastError();
    }
    __except(filter(GetExceptionInformation())) { caught = 1; error = ex_error; }
    READ_SP(after);
    if (caught) {
        printf("step %u kind=%u exception=%08lx flags=%08lx params=%lu op=%lu fault=%08lx error=%08lx guards=%d stack=%d\n",
               step, kind, (unsigned long)ex_code, (unsigned long)ex_flags, (unsigned long)ex_count,
               (unsigned long)ex_operation, (unsigned long)ex_address, (unsigned long)error,
               guard[0] == 0x13579bdfu && guard[1] == 0x2468ace0u && guard[2] == 0x76543210u,
               before == after);
    } else {
        printf("step %u kind=%u return=%08lx error=%08lx guards=%d stack=%d\n", step, kind,
               (unsigned long)(DWORD)result, (unsigned long)error,
               guard[0] == 0x13579bdfu && guard[1] == 0x2468ace0u && guard[2] == 0x76543210u,
               before == after);
    }
    fflush(stdout);
    fprintf(stderr, "probe-step %s %u end\n", scenario, step);
    fflush(stderr);
}

int main(int argc, char **argv)
{
    HMODULE module;
    FARPROC proc;
    char path[MAX_PATH];
    const void *clsid = &valid_clsid, *riid = &valid_riid;
    const char *scenario;
    int warm = 0;
    unsigned step = 0;
    if (argc != 3) fatal("expected dll and scenario");
    scenario = argv[2];
    printf("case %s\n", scenario);
    fflush(stdout);
    if (!strncmp(scenario, "warm-", 5)) { warm = 1; scenario += 5; }
    if (!strcmp(scenario, "clsid")) clsid = (void *)bad_clsid;
    else if (!strcmp(scenario, "riid")) riid = (void *)bad_riid;
    else if (!strcmp(scenario, "both")) { clsid = (void *)bad_clsid; riid = (void *)bad_riid; }
    else if (!strcmp(scenario, "null-clsid")) clsid = NULL;
    else if (!strcmp(scenario, "null-riid")) riid = NULL;
    else if (!strcmp(scenario, "null-both")) { clsid = NULL; riid = NULL; }
    else if (!strcmp(scenario, "low-clsid")) clsid = (void *)(uintptr_t)1;
    else if (!strcmp(scenario, "low-riid")) riid = (void *)(uintptr_t)1;
    else if (!strcmp(scenario, "low-both")) { clsid = (void *)(uintptr_t)1; riid = (void *)(uintptr_t)1; }
    else if (!strcmp(scenario, "null-low")) { clsid = NULL; riid = (void *)(uintptr_t)1; }
    else if (!strcmp(scenario, "low-null")) { clsid = (void *)(uintptr_t)1; riid = NULL; }
    else if (strcmp(scenario, "valid") && strcmp(scenario, "control")) fatal("unknown scenario");
    if (warm && strcmp(scenario, "clsid") && strcmp(scenario, "riid") && strcmp(scenario, "both"))
        fatal("invalid warm case");
    ensure_unmapped(bad_clsid); ensure_unmapped(bad_riid);
    guard = VirtualAlloc((void *)(uintptr_t)0x34560000u, 0x10000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    if (guard != (ULONG_PTR *)(uintptr_t)0x34560000u) fatal("fixed output guard allocation");
    module = LoadLibraryA(argv[1]);
    if (!module || !GetModuleFileNameA(module, path, sizeof(path))) fatal("load/path");
    fprintf(stderr, "loaded module: %s\n", path);
    fflush(stderr);
    proc = GetProcAddress(module, "DllGetClassObject"); memcpy(&class_object, &proc, sizeof(proc));
    proc = GetProcAddress(module, "GameInputCreate"); memcpy(&create, &proc, sizeof(proc));
    if (!class_object || !create) fatal("lookup");
    if (!strcmp(scenario, "control")) invoke(argv[2], step++, 2, clsid, riid);
    if (warm) invoke(argv[2], step++, 1, clsid, riid);
    invoke(argv[2], step++, 0, clsid, riid);
    invoke(argv[2], step++, 0, clsid, riid);
    invoke(argv[2], step++, 0, &valid_clsid, &valid_riid);
    invoke(argv[2], step++, 0, clsid, riid);
    if (!FreeLibrary(module) || !VirtualFree(guard, 0, MEM_RELEASE)) fatal("cleanup");
    return 0;
}
