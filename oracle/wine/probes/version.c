#include <stdio.h>
#include <windows.h>
#include <winver.h>

int main(void)
{
    char tmpfile[1] = {0};
    UINT tmpfilelen = sizeof(tmpfile);
    DWORD null_srcdir, null_srcfilename;

    null_srcdir = VerInstallFileA(0, "source.dll", "dest.dll", NULL, NULL, NULL,
                                  tmpfile, &tmpfilelen);
    tmpfilelen = sizeof(tmpfile);
    null_srcfilename = VerInstallFileA(0, NULL, "dest.dll", ".", NULL, NULL,
                                       tmpfile, &tmpfilelen);

    printf("null_srcdir=0x%08lx\n", (unsigned long)null_srcdir);
    printf("null_srcfilename=0x%08lx\n", (unsigned long)null_srcfilename);
    return 0;
}
