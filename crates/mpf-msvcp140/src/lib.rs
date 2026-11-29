//! `_Syserror_map` and both `_Winerror_map` overloads from Wine's `msvcp90/misc.c`
//! when built with `_MSVCP_VER=140`. Uses Windows CRT errno values, not host errno.
// Copyright 2010 Piotr Caban for CodeWeavers

const SYSERRORS: &[(i32, &str)] = &[
    (0, "success"),                                            // SUCC
    (1, "operation not permitted"),                            // EPERM
    (2, "no such file or directory"),                          // ENOENT
    (3, "no such process"),                                    // ESRCH
    (4, "interrupted system call"),                            // EINTR
    (5, "input/output error"),                                 // EIO
    (6, "no such device or address"),                          // ENXIO
    (7, "argument list too long"),                             // E2BIG
    (8, "exec format error"),                                  // ENOEXEC
    (9, "bad file descriptor"),                                // EBADF
    (10, "no child processes"),                                // ECHILD
    (11, "resource temporarily unavailable"),                  // EAGAIN
    (12, "cannot allocate memory"),                            // ENOMEM
    (13, "permission denied"),                                 // EACCES
    (14, "bad address"),                                       // EFAULT
    (16, "device or resource busy"),                           // EBUSY
    (17, "file exists"),                                       // EEXIST
    (18, "invalid cross-device link"),                         // EXDEV
    (19, "no such device"),                                    // ENODEV
    (20, "not a directory"),                                   // ENOTDIR
    (21, "is a directory"),                                    // EISDIR
    (22, "invalid argument"),                                  // EINVAL
    (23, "too many open files in system"),                     // ENFILE
    (24, "too many open files"),                               // EMFILE
    (25, "inappropriate ioctl for device"),                    // ENOTTY
    (27, "file too large"),                                    // EFBIG
    (28, "no space left on device"),                           // ENOSPC
    (29, "illegal seek"),                                      // ESPIPE
    (30, "read-only file system"),                             // EROFS
    (31, "too many links"),                                    // EMLINK
    (32, "broken pipe"),                                       // EPIPE
    (33, "numerical argument out of domain"),                  // EDOM
    (34, "numerical result out of range"),                     // ERANGE
    (36, "resource deadlock avoided"),                         // EDEADLK
    (38, "file name too long"),                                // ENAMETOOLONG
    (39, "no locks available"),                                // ENOLCK
    (40, "function not implemented"),                          // ENOSYS
    (41, "directory not empty"),                               // ENOTEMPTY
    (42, "invalid or incomplete multibyte or wide character"), // EILSEQ
    (100, "address already in use"),                           // EADDRINUSE
    (101, "cannot assign requested address"),                  // EADDRNOTAVAIL
    (102, "address family not supported by protocol"),         // EAFNOSUPPORT
    (103, "operation already in progress"),                    // EALREADY
    (104, "not a data message"),                               // EBADMSG
    (105, "operation Canceled"),                               // ECANCELED
    (106, "software caused connection abort"),                 // ECONNABORTED
    (107, "connection refused"),                               // ECONNREFUSED
    (108, "connection reset by peer"),                         // ECONNRESET
    (109, "destination address required"),                     // EDESTADDRREQ
    (110, "no route to host"),                                 // EHOSTUNREACH
    (111, "identifier removed"),                               // EIDRM
    (112, "operation now in progress"),                        // EINPROGRESS
    (113, "transport endpoint is already connected"),          // EISCONN
    (114, "too many symbolic links encountered"),              // ELOOP
    (115, "message too long"),                                 // EMSGSIZE
    (116, "network is down"),                                  // ENETDOWN
    (117, "network dropped connection because of reset"),      // ENETRESET
    (118, "network is unreachable"),                           // ENETUNREACH
    (119, "no buffer space available"),                        // ENOBUFS
    (120, "no data available"),                                // ENODATA
    (121, "link has been severed"),                            // ENOLINK
    (122, "no message of desired type"),                       // ENOMSG
    (123, "protocol not available"),                           // ENOPROTOOPT
    (124, "out of streams resources"),                         // ENOSR
    (125, "device not a stream"),                              // ENOSTR
    (126, "transport endpoint is not connected"),              // ENOTCONN
    (127, "state not recoverable"),                            // ENOTRECOVERABLE
    (128, "socket operation on non-socket"),                   // ENOTSOCK
    (129, "not supported"),                                    // ENOTSUP
    (130, "operation not supported on transport endpoint"),    // EOPNOTSUPP
    (132, "value too large for defined data type"),            // EOVERFLOW
    (133, "owner died"),                                       // EOWNERDEAD
    (134, "protocol error"),                                   // EPROTO
    (135, "protocol not supported"),                           // EPROTONOSUPPORT
    (136, "protocol wrong type for socket"),                   // EPROTOTYPE
    (137, "timer expired"),                                    // ETIME
    (138, "connection timed out"),                             // ETIMEDOUT
    (139, "text file busy"),                                   // ETXTBSY
    (140, "operation would block"),                            // EWOULDBLOCK
];

const WINERRORS: &[(i32, i32)] = &[
    (1, 40),      // ERROR_INVALID_FUNCTION → ENOSYS
    (2, 2),       // ERROR_FILE_NOT_FOUND → ENOENT
    (3, 2),       // ERROR_PATH_NOT_FOUND → ENOENT
    (4, 24),      // ERROR_TOO_MANY_OPEN_FILES → EMFILE
    (5, 13),      // ERROR_ACCESS_DENIED → EACCES
    (6, 22),      // ERROR_INVALID_HANDLE → EINVAL
    (8, 12),      // ERROR_NOT_ENOUGH_MEMORY → ENOMEM
    (12, 13),     // ERROR_INVALID_ACCESS → EACCES
    (14, 12),     // ERROR_OUTOFMEMORY → ENOMEM
    (15, 19),     // ERROR_INVALID_DRIVE → ENODEV
    (16, 13),     // ERROR_CURRENT_DIRECTORY → EACCES
    (17, 18),     // ERROR_NOT_SAME_DEVICE → EXDEV
    (19, 13),     // ERROR_WRITE_PROTECT → EACCES
    (20, 19),     // ERROR_BAD_UNIT → ENODEV
    (21, 11),     // ERROR_NOT_READY → EAGAIN
    (25, 5),      // ERROR_SEEK → EIO
    (29, 5),      // ERROR_WRITE_FAULT → EIO
    (30, 5),      // ERROR_READ_FAULT → EIO
    (32, 13),     // ERROR_SHARING_VIOLATION → EACCES
    (33, 39),     // ERROR_LOCK_VIOLATION → ENOLCK
    (39, 28),     // ERROR_HANDLE_DISK_FULL → ENOSPC
    (50, 129),    // ERROR_NOT_SUPPORTED → ENOTSUP
    (55, 19),     // ERROR_DEV_NOT_EXIST → ENODEV
    (80, 17),     // ERROR_FILE_EXISTS → EEXIST
    (82, 13),     // ERROR_CANNOT_MAKE → EACCES
    (87, 22),     // ERROR_INVALID_PARAMETER → EINVAL
    (110, 5),     // ERROR_OPEN_FAILED → EIO
    (111, 38),    // ERROR_BUFFER_OVERFLOW → ENAMETOOLONG
    (112, 28),    // ERROR_DISK_FULL → ENOSPC
    (123, 2),     // ERROR_INVALID_NAME → ENOENT
    (131, 22),    // ERROR_NEGATIVE_SEEK → EINVAL
    (142, 16),    // ERROR_BUSY_DRIVE → EBUSY
    (145, 41),    // ERROR_DIR_NOT_EMPTY → ENOTEMPTY
    (170, 16),    // ERROR_BUSY → EBUSY
    (183, 17),    // ERROR_ALREADY_EXISTS → EEXIST
    (212, 39),    // ERROR_LOCKED → ENOLCK
    (267, 22),    // ERROR_DIRECTORY → EINVAL
    (995, 105),   // ERROR_OPERATION_ABORTED → ECANCELED
    (998, 13),    // ERROR_NOACCESS → EACCES
    (1011, 5),    // ERROR_CANTOPEN → EIO
    (1012, 5),    // ERROR_CANTREAD → EIO
    (1013, 5),    // ERROR_CANTWRITE → EIO
    (1237, 11),   // ERROR_RETRY → EAGAIN
    (2401, 16),   // ERROR_OPEN_FILES → EBUSY
    (2404, 16),   // ERROR_DEVICE_IN_USE → EBUSY
    (4393, 22),   // ERROR_REPARSE_TAG_INVALID → EINVAL
    (10004, 4),   // WSAEINTR → EINTR
    (10009, 9),   // WSAEBADF → EBADF
    (10013, 13),  // WSAEACCES → EACCES
    (10014, 14),  // WSAEFAULT → EFAULT
    (10022, 22),  // WSAEINVAL → EINVAL
    (10024, 24),  // WSAEMFILE → EMFILE
    (10035, 140), // WSAEWOULDBLOCK → EWOULDBLOCK
    (10036, 112), // WSAEINPROGRESS → EINPROGRESS
    (10037, 103), // WSAEALREADY → EALREADY
    (10038, 128), // WSAENOTSOCK → ENOTSOCK
    (10039, 109), // WSAEDESTADDRREQ → EDESTADDRREQ
    (10040, 115), // WSAEMSGSIZE → EMSGSIZE
    (10041, 136), // WSAEPROTOTYPE → EPROTOTYPE
    (10042, 123), // WSAENOPROTOOPT → ENOPROTOOPT
    (10043, 135), // WSAEPROTONOSUPPORT → EPROTONOSUPPORT
    (10045, 130), // WSAEOPNOTSUPP → EOPNOTSUPP
    (10047, 102), // WSAEAFNOSUPPORT → EAFNOSUPPORT
    (10048, 100), // WSAEADDRINUSE → EADDRINUSE
    (10049, 101), // WSAEADDRNOTAVAIL → EADDRNOTAVAIL
    (10050, 116), // WSAENETDOWN → ENETDOWN
    (10051, 118), // WSAENETUNREACH → ENETUNREACH
    (10052, 117), // WSAENETRESET → ENETRESET
    (10053, 106), // WSAECONNABORTED → ECONNABORTED
    (10054, 108), // WSAECONNRESET → ECONNRESET
    (10055, 119), // WSAENOBUFS → ENOBUFS
    (10056, 113), // WSAEISCONN → EISCONN
    (10057, 126), // WSAENOTCONN → ENOTCONN
    (10060, 138), // WSAETIMEDOUT → ETIMEDOUT
    (10061, 107), // WSAECONNREFUSED → ECONNREFUSED
    (10063, 38),  // WSAENAMETOOLONG → ENAMETOOLONG
    (10065, 110), // WSAEHOSTUNREACH → EHOSTUNREACH
];

pub fn syserror_map(errno: i32) -> &'static str {
    for &(code, message) in SYSERRORS {
        if code == errno {
            return message;
        }
    }
    "unknown error"
}

pub fn winerror_map(error: i32) -> i32 {
    match WINERRORS.binary_search_by_key(&error, |&(code, _)| code) {
        Ok(index) => WINERRORS[index].1,
        Err(_) => 0,
    }
}

pub fn winerror_map_str(error: i32) -> &'static str {
    syserror_map(winerror_map(error))
}

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
