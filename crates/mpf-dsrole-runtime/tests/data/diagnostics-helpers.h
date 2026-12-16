/* Module-local hooks/channel lookup adapted from the validated target probes. */
#ifndef DSROLE_DIAGNOSTICS_HELPERS_H
#define DSROLE_DIAGNOSTICS_HELPERS_H
#include <windows.h>
#include <ntsecapi.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

typedef DWORD (WINAPI *get_fn)(const WCHAR *, int, BYTE **);
typedef void (WINAPI *free_fn)(void *);
typedef ULONG (WINAPI *convert_fn)(NTSTATUS);
typedef LONG (WINAPI *status_fn)(void);
static struct diagnostic_patch { ULONG_PTR *slot, original, replacement; DWORD protection; } patches[4];
static unsigned patch_count;
static void die(const char *message)
{
    fprintf(stderr, "probe failure: %s\n", message);
    ExitProcess(90);
}
static void *hook(HMODULE module, const char *name, void *replacement)
{
    BYTE *base = (BYTE *)module;
    IMAGE_NT_HEADERS *nt = (void *)(base + ((IMAGE_DOS_HEADER *)base)->e_lfanew);
    IMAGE_IMPORT_DESCRIPTOR *d = (void *)(base + nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT].VirtualAddress);
    ULONG_PTR *slot = NULL;
    unsigned matches = 0;
    DWORD old, ignored;
    void *original;
    for (; d->Name; ++d) {
        IMAGE_THUNK_DATA *n, *p;
        if (!d->OriginalFirstThunk) die("import lookup absent");
        n = (void *)(base + d->OriginalFirstThunk); p = (void *)(base + d->FirstThunk);
        for (; n->u1.AddressOfData; ++n, ++p) {
            IMAGE_IMPORT_BY_NAME *entry;
            if (IMAGE_SNAP_BY_ORDINAL(n->u1.Ordinal)) continue;
            entry = (void *)(base + n->u1.AddressOfData);
            if (!strcmp((const char *)entry->Name, name)) { slot = &p->u1.Function; ++matches; }
        }
    }
    if (matches != 1 || !slot || !*slot || patch_count == 4) die("missing/ambiguous import");
    if (!VirtualProtect(slot, sizeof(*slot), PAGE_READWRITE, &old)) die("unprotect IAT");
    original = (void *)(uintptr_t)*slot;
    patches[patch_count].slot = slot; patches[patch_count].original = *slot;
    patches[patch_count].replacement = (ULONG_PTR)replacement; patches[patch_count].protection = old;
    ++patch_count; *slot = (ULONG_PTR)replacement;
    if (!VirtualProtect(slot, sizeof(*slot), old, &ignored)) die("protect IAT");
    return original;
}
static void restore_imports(void)
{
    while (patch_count) {
        struct diagnostic_patch *p = &patches[--patch_count]; DWORD old, ignored;
        if (*p->slot != p->replacement || !VirtualProtect(p->slot, sizeof(*p->slot), PAGE_READWRITE, &old) || old != p->protection)
            die("IAT hook/protection changed");
        *p->slot = p->original;
        if (!VirtualProtect(p->slot, sizeof(*p->slot), old, &ignored) || *p->slot != p->original) die("restore IAT");
    }
}
static HMODULE load(const char *name)
{
    char path[MAX_PATH];
    HMODULE module = LoadLibraryA(name);
    if (!module || !GetModuleFileNameA(module, path, sizeof(path))) die("load/path");
    fprintf(stderr, "loaded module: %s\n", path);
    return module;
}
#endif
