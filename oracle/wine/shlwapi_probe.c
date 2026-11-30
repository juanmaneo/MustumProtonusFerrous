#include <shlwapi.h>
#include <stddef.h>
#include <stdio.h>

int main(void)
{
    static const WCHAR path[] = L"dir\\file.txt";
    static const WCHAR url_path[] = L"file://folder/test.txt";
    static const WCHAR unc[] = L"\\\\server\\share";
    static const WCHAR drive_path[] = L"C:\\folder";
    int logical;

    logical = StrCmpLogicalW(L"file2", L"file10");
    printf("path_find_file_name=%td\n", PathFindFileNameW(path) - path);
    printf("path_find_extension=%td\n", PathFindExtensionW(path) - path);
    printf("path_is_relative_file_url=%d\n", PathIsRelativeW(url_path));
    printf("path_is_unc=%d\n", PathIsUNCW(unc));
    printf("path_is_root_unc=%d\n", PathIsRootW(unc));
    printf("path_skip_root_drive=%td\n", PathSkipRootW(drive_path) - drive_path);
    printf("str_cmp_logical=%d\n", (logical > 0) - (logical < 0));
    printf("str_to_int=%d\n", StrToIntW(L"-55"));
    return 0;
}
