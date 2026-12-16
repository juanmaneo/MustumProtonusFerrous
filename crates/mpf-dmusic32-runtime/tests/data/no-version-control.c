/* A native DLL with deliberately no RT_VERSION, for the live negative control. */
__declspec(dllexport) int no_version_control(void);
int no_version_control(void) { return 0; }
