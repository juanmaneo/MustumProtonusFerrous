/* Live oracle probe for VerFindFileA/W.
 *
 * Creates a small tree under the base directory given as argv[1] (a Wine path),
 * places a file (or a directory) in the app/windows/system directories as each
 * scenario needs, and prints the flags and output buffers for both the A and W
 * entry points.
 *
 * The Rust test parses this output, replays the same file placement on the
 * host, and compares its own VerFindFileA/W results. */
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <stdio.h>
#include <string.h>

#define FILE_NAME "oracle.dll"

static char appdir[MAX_PATH];
static char windir[MAX_PATH];
static char sysdir[MAX_PATH];

static void join(char *out, const char *dir, const char *file)
{
    size_t len;
    strcpy(out, dir);
    len = strlen(out);
    if (len && out[len - 1] != '\\') strcat(out, "\\");
    strcat(out, file);
}

static void widen(WCHAR *out, const char *in)
{
    while (*in) *out++ = (WCHAR)(unsigned char)*in++;
    *out = 0;
}

static void narrow(char *out, const WCHAR *in)
{
    while (*in) *out++ = (char)*in++;
    *out = 0;
}

static void remove_at(const char *dir, const char *name)
{
    char path[MAX_PATH];
    join(path, dir, name);
    DeleteFileA(path);
    RemoveDirectoryA(path);
}

static void clear_file(void)
{
    remove_at(appdir, FILE_NAME);
    remove_at(windir, FILE_NAME);
    remove_at(sysdir, FILE_NAME);
}

static void make_file(const char *dir, const char *name)
{
    char path[MAX_PATH];
    HANDLE h;
    join(path, dir, name);
    h = CreateFileA(path, GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, 0, NULL);
    if (h != INVALID_HANDLE_VALUE) CloseHandle(h);
}

static void make_dir(const char *dir, const char *name)
{
    char path[MAX_PATH];
    join(path, dir, name);
    CreateDirectoryA(path, NULL);
}

struct scenario {
    const char *name;
    DWORD flags;
    int has_file;   /* filename argument present */
    int has_app;    /* app_dir argument present (non-NULL) */
    int kind;       /* 0 = absent, 1 = file, 2 = directory */
    int in_app;
    int in_win;
    int in_sys;
    UINT curcap;
    UINT destcap;
    int null_cur;
    int null_dest;
};

static const struct scenario scenarios[] = {
    /* shared, file in system */
    { "shared_sys", VFFF_ISSHAREDFILE, 1, 1, 1, 0, 0, 1, MAX_PATH, MAX_PATH, 0, 0 },
    /* shared, file in app only */
    { "shared_app", VFFF_ISSHAREDFILE, 1, 1, 1, 1, 0, 0, MAX_PATH, MAX_PATH, 0, 0 },
    /* shared, file nowhere */
    { "shared_none", VFFF_ISSHAREDFILE, 1, 1, 0, 0, 0, 0, MAX_PATH, MAX_PATH, 0, 0 },
    /* shared, no filename */
    { "shared_nofile", VFFF_ISSHAREDFILE, 0, 1, 0, 0, 0, 0, MAX_PATH, MAX_PATH, 0, 0 },
    /* shared, no app_dir, file in system */
    { "shared_noapp_sys", VFFF_ISSHAREDFILE, 1, 0, 1, 0, 0, 1, MAX_PATH, MAX_PATH, 0, 0 },
    /* non-shared, file in app */
    { "private_app", 0, 1, 1, 1, 1, 0, 0, MAX_PATH, MAX_PATH, 0, 0 },
    /* non-shared, file in windows */
    { "private_win", 0, 1, 1, 1, 0, 1, 0, MAX_PATH, MAX_PATH, 0, 0 },
    /* non-shared, file in system */
    { "private_sys", 0, 1, 1, 1, 0, 0, 1, MAX_PATH, MAX_PATH, 0, 0 },
    /* non-shared, file nowhere, app present */
    { "private_none", 0, 1, 1, 0, 0, 0, 0, MAX_PATH, MAX_PATH, 0, 0 },
    /* non-shared, no filename */
    { "private_nofile", 0, 0, 1, 0, 0, 0, 0, MAX_PATH, MAX_PATH, 0, 0 },
    /* non-shared, no app_dir, file nowhere */
    { "private_noapp_none", 0, 1, 0, 0, 0, 0, 0, MAX_PATH, MAX_PATH, 0, 0 },
    /* buffer too small for dest */
    { "small_dest", VFFF_ISSHAREDFILE, 1, 1, 1, 0, 0, 1, MAX_PATH, 4, 0, 0 },
    /* buffer too small for cur */
    { "small_cur", VFFF_ISSHAREDFILE, 1, 1, 1, 0, 0, 1, 4, MAX_PATH, 0, 0 },
    /* null dest buffer */
    { "null_dest", VFFF_ISSHAREDFILE, 1, 1, 1, 0, 0, 1, MAX_PATH, MAX_PATH, 0, 1 },
    /* null cur buffer */
    { "null_cur", VFFF_ISSHAREDFILE, 1, 1, 1, 0, 0, 1, MAX_PATH, MAX_PATH, 1, 0 },
    /* directory named like the file, in app */
    { "dir_in_app", 0, 1, 1, 2, 1, 0, 0, MAX_PATH, MAX_PATH, 0, 0 },
    /* directory named like the file, in system (shared) */
    { "dir_in_sys", VFFF_ISSHAREDFILE, 1, 1, 2, 0, 0, 1, MAX_PATH, MAX_PATH, 0, 0 },
};

static void run_one(const struct scenario *s)
{
    char cur[MAX_PATH], dest[MAX_PATH];
    char text[MAX_PATH];
    WCHAR wcur[MAX_PATH], wdest[MAX_PATH];
    WCHAR wfile[MAX_PATH], wapp[MAX_PATH];
    UINT curlen, destlen;
    DWORD ret;
    char *file = s->has_file ? (char *)FILE_NAME : NULL;
    char *app = s->has_app ? appdir : NULL;
    char *curp = s->null_cur ? NULL : cur;
    char *destp = s->null_dest ? NULL : dest;
    WCHAR *wcurp = s->null_cur ? NULL : wcur;
    WCHAR *wdestp = s->null_dest ? NULL : wdest;

    clear_file();
    if (s->kind == 1) {
        if (s->in_app) make_file(appdir, FILE_NAME);
        if (s->in_win) make_file(windir, FILE_NAME);
        if (s->in_sys) make_file(sysdir, FILE_NAME);
    } else if (s->kind == 2) {
        if (s->in_app) make_dir(appdir, FILE_NAME);
        if (s->in_win) make_dir(windir, FILE_NAME);
        if (s->in_sys) make_dir(sysdir, FILE_NAME);
    }

    printf("scenario name=%s flags=%08lx file=%d app=%d kind=%d in_app=%d in_win=%d in_sys=%d"
           " curcap=%u destcap=%u null_cur=%d null_dest=%d\n",
           s->name, (unsigned long)s->flags, s->has_file, s->has_app, s->kind,
           s->in_app, s->in_win, s->in_sys, s->curcap, s->destcap, s->null_cur, s->null_dest);

    /* Full-size call: capture the complete directory strings and the base
     * flags, so the Rust side can compare against its own full paths. */
    memset(cur, 0, sizeof(cur));
    memset(dest, 0, sizeof(dest));
    curlen = MAX_PATH;
    destlen = MAX_PATH;
    ret = VerFindFileA(s->flags, file, NULL, app, cur, &curlen, dest, &destlen);
    printf("Afull flags=%08lx cur=[%s] curlen=%u dest=[%s] destlen=%u\n",
           (unsigned long)ret, cur, curlen, dest, destlen);

    /* Capped call: exercise the buffer-size behavior. */
    memset(cur, 0, sizeof(cur));
    memset(dest, 0, sizeof(dest));
    curlen = s->curcap;
    destlen = s->destcap;
    ret = VerFindFileA(s->flags, file, NULL, app, curp, &curlen, destp, &destlen);
    printf("A flags=%08lx cur=", (unsigned long)ret);
    if (curp) printf("[%s]", cur); else printf("NULL");
    printf(" curlen=%u dest=", curlen);
    if (destp) printf("[%s]", dest); else printf("NULL");
    printf(" destlen=%u\n", destlen);

    widen(wfile, FILE_NAME);
    widen(wapp, appdir);
    memset(wcur, 0, sizeof(wcur));
    memset(wdest, 0, sizeof(wdest));
    curlen = MAX_PATH;
    destlen = MAX_PATH;
    ret = VerFindFileW(s->flags, s->has_file ? wfile : NULL, NULL,
                       s->has_app ? wapp : NULL, wcur, &curlen, wdest, &destlen);
    narrow(text, wcur);
    printf("Wfull flags=%08lx cur=[%s] curlen=%u", (unsigned long)ret, text, curlen);
    narrow(text, wdest);
    printf(" dest=[%s] destlen=%u\n", text, destlen);

    memset(wcur, 0, sizeof(wcur));
    memset(wdest, 0, sizeof(wdest));
    curlen = s->curcap;
    destlen = s->destcap;
    ret = VerFindFileW(s->flags, s->has_file ? wfile : NULL, NULL,
                       s->has_app ? wapp : NULL, wcurp, &curlen, wdestp, &destlen);
    printf("W flags=%08lx cur=", (unsigned long)ret);
    if (wcurp) { narrow(text, wcur); printf("[%s]", text); } else printf("NULL");
    printf(" curlen=%u dest=", curlen);
    if (wdestp) { narrow(text, wdest); printf("[%s]", text); } else printf("NULL");
    printf(" destlen=%u\n", destlen);
}

int main(int argc, char **argv)
{
    char base[MAX_PATH];
    size_t i;

    if (argc < 2) {
        fprintf(stderr, "usage: %s <base>\n", argv[0]);
        return 2;
    }
    strcpy(base, argv[1]);
    join(appdir, base, "app");
    CreateDirectoryA(base, NULL);
    CreateDirectoryA(appdir, NULL);
    GetWindowsDirectoryA(windir, sizeof(windir));
    GetSystemDirectoryA(sysdir, sizeof(sysdir));

    printf("base=[%s]\n", base);
    printf("windir=[%s]\n", windir);
    printf("sysdir=[%s]\n", sysdir);

    for (i = 0; i < sizeof(scenarios) / sizeof(scenarios[0]); i++)
        run_one(&scenarios[i]);

    clear_file();
    return 0;
}
