#include <windows.h>
#include <stdio.h>
#include <string.h>
#include "exports_generated.h"

int main(void)
{
    HMODULE module = LoadLibraryA("d3dx11_42.dll");
    HMODULE target_module = LoadLibraryA("d3dx11_43.dll");
    size_t index;

    if (!module)
    {
        printf("load-failed=%lu\n", (unsigned long)GetLastError());
        return 2;
    }

    for (index = 0; index < sizeof(exports) / sizeof(exports[0]); ++index)
    {
        const struct export_row *row = &exports[index];
        FARPROC by_name = GetProcAddress(module, row->name);
        FARPROC by_ordinal = GetProcAddress(module, MAKEINTRESOURCEA(row->ordinal));
        int import_target_present = -1;

        if (row->imported)
        {
            FARPROC target = target_module ? GetProcAddress(target_module, row->name) : NULL;
            import_target_present = target != NULL;
        }

        printf("ordinal=%u name=%s named=%d ordinal_present=%d import_target_present=",
               (unsigned int)row->ordinal, row->name, by_name != NULL, by_ordinal != NULL);
        if (import_target_present < 0) printf("-\n");
        else printf("%d\n", import_target_present);
    }

    {
        typedef BOOL (WINAPI *check_version_fn)(UINT, UINT);
        FARPROC procedure = GetProcAddress(module, "D3DX11CheckVersion");
        check_version_fn check_version;
        static const UINT d3d_versions[] = {0, 6, 7, 8, 0xffffffffu};
        static const UINT d3dx_versions[] = {0, 41, 42, 43, 0xffffffffu};
        size_t d3d_index, d3dx_index;

        if (!procedure || sizeof(check_version) != sizeof(procedure)) return 3;
        memcpy(&check_version, &procedure, sizeof(check_version));
        for (d3d_index = 0; d3d_index < sizeof(d3d_versions) / sizeof(d3d_versions[0]); ++d3d_index)
        {
            for (d3dx_index = 0; d3dx_index < sizeof(d3dx_versions) / sizeof(d3dx_versions[0]); ++d3dx_index)
            {
                printf("check_version d3d=%u d3dx=%u result=%d\n",
                       d3d_versions[d3d_index], d3dx_versions[d3dx_index],
                       check_version(d3d_versions[d3d_index], d3dx_versions[d3dx_index]));
            }
        }
    }

    if (target_module) FreeLibrary(target_module);
    FreeLibrary(module);
    return 0;
}
