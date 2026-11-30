#include <shlobj.h>
#include <stdio.h>

static const BYTE base_pidl[] = {3, 0, 0xaa, 0, 0};
static const BYTE item_pidl[] = {4, 0, 0xbb, 0xcc, 0, 0};

static void print_append_result(const char *prefix, BOOL append)
{
    LPITEMIDLIST result = ILAppendID(ILClone((LPCITEMIDLIST)base_pidl),
                                     (LPCSHITEMID)item_pidl, append);
    LPITEMIDLIST next;

    if (!result) {
        printf("%s_ok=0\n", prefix);
        return;
    }

    next = ILGetNext(result);
    printf("%s_ok=1\n", prefix);
    printf("%s_size=%u\n", prefix, ILGetSize(result));
    printf("%s_first_cb=%u\n", prefix, result->mkid.cb);
    printf("%s_second_cb=%u\n", prefix, next ? next->mkid.cb : 0);
    ILFree(result);
}

int main(void)
{
    print_append_result("append", TRUE);
    print_append_result("prepend", FALSE);
    return 0;
}
