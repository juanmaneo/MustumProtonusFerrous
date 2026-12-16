#ifndef DSROLE_CALLER_SEH_H
#define DSROLE_CALLER_SEH_H

typedef void (*seh_action)(void);
void seh_expect(seh_action action, DWORD code, ULONG_PTR operation, ULONG_PTR address);

#endif
