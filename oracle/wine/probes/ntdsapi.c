#include <windows.h>
#include <ntdsapi.h>
#include <stdio.h>

int main(void)
{
    DWORD bind_a = DsBindA(NULL, NULL, NULL);
    DWORD bind_w = DsBindW(NULL, NULL, NULL);

    printf("ds_bind_a=0x%08lx\n", (unsigned long)bind_a);
    printf("ds_bind_w=0x%08lx\n", (unsigned long)bind_w);
    return 0;
}
