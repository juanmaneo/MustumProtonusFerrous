#include <windows.h>
#include <stdio.h>

typedef HRESULT (WINAPI *registration_fn)(void);
typedef VOID (WINAPI *service_main_fn)(DWORD, LPWSTR *);

static const char *names[] = {"DllRegisterServer", "DllUnregisterServer", "ServiceMain"};

int main(void)
{
    HMODULE module = LoadLibraryW(L"fntcache.dll");
    char path[MAX_PATH];
    unsigned int i;
    HRESULT result;

    if (!module)
    {
        printf("load-error=%lu\n", GetLastError());
        return 2;
    }

    GetModuleFileNameA(module, path, MAX_PATH);
    printf("module=%s\n", path);
    for (i = 0; i < sizeof(names) / sizeof(names[0]); ++i)
    {
        FARPROC named = GetProcAddress(module, names[i]);
        FARPROC ordinal = GetProcAddress(module, (LPCSTR)(ULONG_PTR)(i + 1));
        printf("export=%s ordinal=%u named=%u ordinal_lookup=%u same=%u\n",
               names[i], i + 1, named != NULL, ordinal != NULL, named == ordinal);
        if (!named || !ordinal || named != ordinal) return 3;
    }

    result = ((registration_fn)GetProcAddress(module, names[0]))();
    printf("DllRegisterServer-result=0x%08lx\n", (unsigned long)result);
    if (result != 0) return 4;

    result = ((registration_fn)GetProcAddress(module, names[1]))();
    printf("DllUnregisterServer-result=0x%08lx\n", (unsigned long)result);
    if (result != 0) return 5;

    ((service_main_fn)GetProcAddress(module, names[2]))(0, NULL);
    puts("ServiceMain-returned");
    return 0;
}
