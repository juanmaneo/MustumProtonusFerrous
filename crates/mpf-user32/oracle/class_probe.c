#include <windows.h>
#include <stdio.h>

static LRESULT CALLBACK wp(HWND h, UINT m, WPARAM w, LPARAM l) {
    return DefWindowProcW(h, m, w, l);
}

static ATOM reg_name(const WCHAR *name) {
    WNDCLASSW c = {0};
    c.lpfnWndProc = wp;
    c.hInstance = GetModuleHandleW(0);
    c.lpszClassName = name;
    return RegisterClassW(&c);
}

static ATOM reg_int(UINT_PTR id) {
    WNDCLASSW c = {0};
    c.lpfnWndProc = wp;
    c.hInstance = GetModuleHandleW(0);
    c.lpszClassName = (LPCWSTR)id;
    return RegisterClassW(&c);
}

int main(void) {
    HINSTANCE hi = GetModuleHandleW(0);
    HWND w;
    WCHAR longname[300];
    ATOM a, b, c;
    DWORD err;

    a = reg_name(L"ProbeClass");
    printf("register=%x\n", a);
    SetLastError(0);
    b = reg_name(L"PROBECLASS"); err = GetLastError();
    printf("duplicate_case=%x err=%lu\n", b, err);
    w = CreateWindowW(L"probeclass", L"t", 0, 0, 0, 1, 1, 0, 0, hi, 0);
    printf("create_ci=%d\n", w != NULL);
    SetLastError(0);
    b = UnregisterClassW(L"ProbeClass", hi); err = GetLastError();
    printf("unregister_live=%d err=%lu\n", b, err);
    DestroyWindow(w);
    printf("unregister_after_destroy=%d\n", UnregisterClassW(L"ProbeClass", hi));
    SetLastError(0);
    b = UnregisterClassW(L"ProbeClass", hi); err = GetLastError();
    printf("unregister_again=%d err=%lu\n", b, err);

    printf("int_1234=%x\n", reg_int(1234));
    SetLastError(0);
    b = reg_name(L"#001234"); err = GetLastError();
    printf("hash_001234=%x err=%lu\n", b, err);
    w = CreateWindowW(L"#1234", L"t", 0, 0, 0, 1, 1, 0, 0, hi, 0);
    printf("create_hash1234=%d\n", w != NULL);
    DestroyWindow(w);
    UnregisterClassW(L"#1234", hi);

    for (int k = 0; k < 255; k++) longname[k] = L'x';
    longname[255] = 0;
    SetLastError(0);
    a = reg_name(longname); err = GetLastError();
    printf("len255=%x err=%lu\n", a, err);
    UnregisterClassW(longname, hi);
    longname[255] = L'x';
    longname[256] = 0;
    SetLastError(0);
    b = reg_name(longname); err = GetLastError();
    printf("len256=%x err=%lu\n", b, err);
    SetLastError(0);
    b = reg_name(L""); err = GetLastError();
    printf("empty=%x err=%lu\n", b, err);
    SetLastError(0);
    w = CreateWindowW(L"#unreg", L"t", 0, 0, 0, 1, 1, 0, 0, hi, 0); err = GetLastError();
    printf("create_unreg=%d err=%lu\n", w != NULL, err);

    a = reg_name(L"AAA");
    b = reg_name(L"BBB");
    printf("aaa=%x bbb=%x\n", a, b);
    UnregisterClassW(L"AAA", hi);
    c = reg_name(L"CCC");
    printf("ccc_reuses_lowest=%x\n", c);
    return 0;
}
