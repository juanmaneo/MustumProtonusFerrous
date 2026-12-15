/* Wine 11.22 dlls/version/version.c: mismatch temp names and FORCEINSTALL reuse. */
#include <windows.h>
#include <stdio.h>
#include <string.h>
#include <winver.h>

static int write_payload(const char *path, const char *payload)
{
    FILE *file = fopen(path, "wb");
    size_t count;
    if (!file) return 0;
    count = fwrite(payload, 1, strlen(payload), file);
    return fclose(file) == 0 && count == strlen(payload);
}

static int has_payload(const char *path, const char *payload)
{
    char buffer[64];
    FILE *file = fopen(path, "rb");
    size_t count;
    if (!file) return 0;
    count = fread(buffer, 1, sizeof(buffer), file);
    fclose(file);
    return count == strlen(payload) && !memcmp(buffer, payload, count);
}

static unsigned int temp_count(const char *directory)
{
    char pattern[1024];
    WIN32_FIND_DATAA data;
    HANDLE search;
    unsigned int count = 0;
    snprintf(pattern, sizeof(pattern), "%s\\ver*.tmp", directory);
    search = FindFirstFileA(pattern, &data);
    if (search == INVALID_HANDLE_VALUE) return 0;
    do { ++count; } while (FindNextFileA(search, &data));
    FindClose(search);
    return count;
}

static int temp_shape(const char *name)
{
    size_t length = strlen(name), i;
    if (length < 9 || length > 12 || strncmp(name, "\\ver", 4) ||
        strcmp(name + length - 4, ".tmp")) return 0;
    for (i = 4; i < length - 4; ++i)
        if (!((name[i] >= '0' && name[i] <= '9') || (name[i] >= 'A' && name[i] <= 'F')))
            return 0;
    return 1;
}

int main(int argc, char **argv)
{
    static const UINT capacities[] = {0, 8, 13, 260};
    char source_dir[1024], source[1024], destination_dir[1024], destination[1024];
    char temp[260], temp_path[1024];
    unsigned int i;
    if (argc != 3) return 2;
    snprintf(source_dir, sizeof(source_dir), "%s\\source", argv[1]);
    snprintf(source, sizeof(source), "%s\\source\\fixture.dll", argv[1]);
    if (!CreateDirectoryA(source_dir, NULL)) return 3;
    for (i = 0; i < sizeof(capacities) / sizeof(capacities[0]); ++i)
    {
        UINT length = capacities[i];
        DWORD result;
        int kept, shape, length_ok;
        snprintf(destination_dir, sizeof(destination_dir), "%s\\cap%u", argv[1], capacities[i]);
        snprintf(destination, sizeof(destination), "%s\\cap%u\\fixture.dll", argv[1], capacities[i]);
        if (!CreateDirectoryA(destination_dir, NULL) || !CopyFileA(argv[2], destination, FALSE) ||
            !write_payload(source, "retained payload")) return 4;
        memset(temp, 0x5a, sizeof(temp));
        result = VerInstallFileA(0, "fixture.dll", "fixture.dll", source_dir,
                                 destination_dir, NULL, temp, &length);
        kept = (result & VIF_TEMPFILE) != 0;
        shape = kept ? temp_shape(temp) : 0;
        length_ok = kept ? length == strlen(temp) + 1 : length == capacities[i];
        snprintf(temp_path, sizeof(temp_path), "%s\\cap%u\\%s", argv[1], capacities[i], kept ? temp : "unused");
        printf("cap%u result=%lu shape=%d length_ok=%d retained=%d temps=%u destination_versioned=%d\n",
               capacities[i], (unsigned long)result, shape, length_ok,
               kept && has_payload(temp_path, "retained payload"), temp_count(destination_dir),
               GetFileVersionInfoSizeA(destination, NULL) != 0);
        if (kept)
        {
            if (!write_payload(source, "changed source")) return 5;
            result = VerInstallFileA(VIFF_FORCEINSTALL, "fixture.dll", "fixture.dll", source_dir,
                                     destination_dir, NULL, temp, &length);
            printf("force%u result=%lu reused=%d temps=%u\n", capacities[i], (unsigned long)result,
                   has_payload(destination, "retained payload"), temp_count(destination_dir));
        }
    }
    return 0;
}
