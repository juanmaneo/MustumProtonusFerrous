#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <stdio.h>
#include <string.h>

static const char *basename(const char *path)
{
    const char *slash = strrchr(path, '\\');
    const char *forward_slash = strrchr(path, '/');

    if (forward_slash && (!slash || forward_slash > slash)) slash = forward_slash;
    return slash ? slash + 1 : path;
}

int main(void)
{
    HMODULE wrapper = LoadLibraryA("twain_32.dll");
    if (!wrapper)
    {
        printf("error=LoadLibrary:%lu\n", GetLastError());
        return 1;
    }

    FARPROC named = GetProcAddress(wrapper, "DSM_Entry");
    FARPROC ordinal = GetProcAddress(wrapper, (LPCSTR)1);
    FARPROC unknown = GetProcAddress(wrapper, "MPF_Unknown_Export");
    HMODULE dsm = GetModuleHandleA("twaindsm.dll");
    FARPROC target = dsm ? GetProcAddress(dsm, "DSM_Entry") : NULL;
    HMODULE owner = NULL;
    char wrapper_path[MAX_PATH];
    char owner_path[MAX_PATH];

    if (!named || !ordinal || !target || named != target || ordinal != target || unknown ||
        !GetModuleHandleExA(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
                            GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                            (LPCSTR)named, &owner) ||
        !GetModuleFileNameA(wrapper, wrapper_path, sizeof(wrapper_path)) ||
        !GetModuleFileNameA(owner, owner_path, sizeof(owner_path)))
    {
        printf("error=forwarder-resolution:%lu\n", GetLastError());
        FreeLibrary(wrapper);
        return 2;
    }

    printf("forwarder=ok named=1 ordinal=1 unknown=0 owner=%s\n", basename(owner_path));
    printf("wrapper=%s\n", wrapper_path);
    FreeLibrary(wrapper);
    return 0;
}
