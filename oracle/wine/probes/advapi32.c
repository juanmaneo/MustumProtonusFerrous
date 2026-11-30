#include <windows.h>
#include <stdio.h>

int main(void)
{
    static const WCHAR scratch[] = L"Software\\MustumOracleAdvapi32NestedCreate";
    static const WCHAR child_path[] = L"Software\\MustumOracleAdvapi32NestedCreate\\Parent\\Child";
    static const WCHAR parent_path[] = L"Software\\MustumOracleAdvapi32NestedCreate\\Parent";
    HKEY child = NULL;
    HKEY parent = NULL;
    LSTATUS create_status;
    LSTATUS parent_status;

    RegDeleteTreeW(HKEY_CURRENT_USER, scratch);
    create_status = RegCreateKeyExW(HKEY_CURRENT_USER, child_path, 0, NULL,
                                    REG_OPTION_NON_VOLATILE, KEY_READ, NULL,
                                    &child, NULL);
    parent_status = RegOpenKeyExW(HKEY_CURRENT_USER, parent_path, 0,
                                  KEY_READ, &parent);

    printf("create_nested=%ld\n", (long)create_status);
    printf("open_parent=%ld\n", (long)parent_status);

    if (parent != NULL) RegCloseKey(parent);
    if (child != NULL) RegCloseKey(child);
    RegDeleteTreeW(HKEY_CURRENT_USER, scratch);
    return 0;
}
