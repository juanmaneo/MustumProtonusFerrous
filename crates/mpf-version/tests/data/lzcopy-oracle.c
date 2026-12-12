#include <windows.h>
#include <stdio.h>
#include <winver.h>

int main(int argc, char **argv)
{
    char destination[MAX_PATH], temp[MAX_PATH];
    WCHAR source_dir_w[MAX_PATH], destination_dir_w[MAX_PATH], temp_w[MAX_PATH];
    UINT temp_length = MAX_PATH, temp_length_w = MAX_PATH;
    DWORD result;
    FILE *file;
    int byte;

    if (argc != 4) return 2;
    result = VerInstallFileA(0, "fixture.dll", "fixture.dll", argv[1], argv[2], NULL,
                            temp, &temp_length);
    snprintf(destination, sizeof(destination), "%s\\fixture.dll", argv[2]);
    file = fopen(destination, "rb");
    if (!file) {
        printf("installA=%lu missing\n", (unsigned long)result);
        return 0;
    }

    printf("installA=%lu data=", (unsigned long)result);
    while ((byte = fgetc(file)) != EOF) printf("%02x", (unsigned int)(unsigned char)byte);
    putchar('\n');
    fclose(file);

    if (!MultiByteToWideChar(CP_ACP, 0, argv[1], -1, source_dir_w, MAX_PATH) ||
        !MultiByteToWideChar(CP_ACP, 0, argv[3], -1, destination_dir_w, MAX_PATH))
        return 3;
    result = VerInstallFileW(0, L"fixture.dll", L"fixture.dll", source_dir_w,
                            destination_dir_w, NULL, temp_w, &temp_length_w);
    snprintf(destination, sizeof(destination), "%s\\fixture.dll", argv[3]);
    file = fopen(destination, "rb");
    if (!file) {
        printf("installW=%lu missing\n", (unsigned long)result);
        return 0;
    }

    printf("installW=%lu data=", (unsigned long)result);
    while ((byte = fgetc(file)) != EOF) printf("%02x", (unsigned int)(unsigned char)byte);
    putchar('\n');
    fclose(file);
    return 0;
}
