/// One export from `dlls/ddeml.dll16/ddeml.dll16.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub ordinal: u16,
    pub name: &'static str,
    pub signature: &'static str,
    pub ret16: bool,
}

/// The spec export table in source order. Unlisted ordinals are not exported by this spec.
pub const EXPORTS: [Export; 27] = [
    Export {
        ordinal: 2,
        name: "DdeInitialize",
        signature: "ptr segptr long long",
        ret16: true,
    },
    Export {
        ordinal: 3,
        name: "DdeUninitialize",
        signature: "long",
        ret16: true,
    },
    Export {
        ordinal: 4,
        name: "DdeConnectList",
        signature: "long long long long ptr",
        ret16: false,
    },
    Export {
        ordinal: 5,
        name: "DdeQueryNextServer",
        signature: "long long",
        ret16: false,
    },
    Export {
        ordinal: 6,
        name: "DdeDisconnectList",
        signature: "long",
        ret16: true,
    },
    Export {
        ordinal: 7,
        name: "DdeConnect",
        signature: "long long long ptr",
        ret16: false,
    },
    Export {
        ordinal: 8,
        name: "DdeDisconnect",
        signature: "long",
        ret16: true,
    },
    Export {
        ordinal: 9,
        name: "DdeQueryConvInfo",
        signature: "long long ptr",
        ret16: true,
    },
    Export {
        ordinal: 10,
        name: "DdeSetUserHandle",
        signature: "long long long",
        ret16: true,
    },
    Export {
        ordinal: 11,
        name: "DdeClientTransaction",
        signature: "long long long long word word long ptr",
        ret16: false,
    },
    Export {
        ordinal: 12,
        name: "DdeAbandonTransaction",
        signature: "long long long",
        ret16: true,
    },
    Export {
        ordinal: 13,
        name: "DdePostAdvise",
        signature: "long long long",
        ret16: true,
    },
    Export {
        ordinal: 14,
        name: "DdeCreateDataHandle",
        signature: "long ptr long long long word word",
        ret16: false,
    },
    Export {
        ordinal: 15,
        name: "DdeAddData",
        signature: "long ptr long long",
        ret16: false,
    },
    Export {
        ordinal: 16,
        name: "DdeGetData",
        signature: "long ptr long long",
        ret16: false,
    },
    Export {
        ordinal: 17,
        name: "DdeAccessData",
        signature: "long ptr",
        ret16: false,
    },
    Export {
        ordinal: 18,
        name: "DdeUnaccessData",
        signature: "long",
        ret16: true,
    },
    Export {
        ordinal: 19,
        name: "DdeFreeDataHandle",
        signature: "long",
        ret16: true,
    },
    Export {
        ordinal: 20,
        name: "DdeGetLastError",
        signature: "long",
        ret16: true,
    },
    Export {
        ordinal: 21,
        name: "DdeCreateStringHandle",
        signature: "long str s_word",
        ret16: false,
    },
    Export {
        ordinal: 22,
        name: "DdeFreeStringHandle",
        signature: "long long",
        ret16: true,
    },
    Export {
        ordinal: 23,
        name: "DdeQueryString",
        signature: "long long ptr long s_word",
        ret16: false,
    },
    Export {
        ordinal: 24,
        name: "DdeKeepStringHandle",
        signature: "long long",
        ret16: true,
    },
    Export {
        ordinal: 26,
        name: "DdeEnableCallback",
        signature: "long long word",
        ret16: true,
    },
    Export {
        ordinal: 27,
        name: "DdeNameService",
        signature: "long long long word",
        ret16: false,
    },
    Export {
        ordinal: 36,
        name: "DdeCmpStringHandles",
        signature: "long long",
        ret16: true,
    },
    Export {
        ordinal: 37,
        name: "DdeReconnect",
        signature: "long",
        ret16: false,
    },
];

/// Finds a spec entry by exported name; names are case-sensitive.
pub fn export(name: &str) -> Option<&'static Export> {
    EXPORTS.iter().find(|entry| entry.name == name)
}
