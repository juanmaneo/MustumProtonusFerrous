#include <windows.h>
#include <stdio.h>
#include <winver.h>

int main(int argc, char **argv)
{
    char destination[MAX_PATH], temp[MAX_PATH];
    UINT temp_length = MAX_PATH;
    DWORD result;
    FILE *file;
    int byte;

    if (argc != 3) return 2;
    result = VerInstallFileA(0, "fixture.dll", "fixture.dll", argv[1], argv[2], NULL,
                            temp, &temp_length);
    snprintf(destination, sizeof(destination), "%s\\fixture.dll", argv[2]);
    file = fopen(destination, "rb");
    if (!file) {
        printf("install=%lu missing\n", (unsigned long)result);
        return 0;
    }

    printf("install=%lu data=", (unsigned long)result);
    while ((byte = fgetc(file)) != EOF) printf("%02x", (unsigned int)(unsigned char)byte);
    putchar('\n');
    fclose(file);
    return 0;
}
