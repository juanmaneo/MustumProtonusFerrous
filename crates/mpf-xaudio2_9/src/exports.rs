pub const MODULE_NAME: &str = "xaudio2_9.dll";

#[derive(PartialEq, Eq)]
pub struct ExportEntry {
    pub ordinal: u16,
    pub name: &'static str,
    pub calling_convention: &'static str,
    pub arg_count: usize,
}

pub const EXPORTS: [ExportEntry; 7] = [
    ExportEntry {
        ordinal: 1,
        name: "XAudio2Create",
        calling_convention: "stdcall",
        arg_count: 3,
    },
    ExportEntry {
        ordinal: 2,
        name: "CreateAudioReverb",
        calling_convention: "stdcall",
        arg_count: 1,
    },
    ExportEntry {
        ordinal: 3,
        name: "CreateAudioVolumeMeter",
        calling_convention: "stdcall",
        arg_count: 1,
    },
    ExportEntry {
        ordinal: 4,
        name: "CreateFX",
        calling_convention: "cdecl",
        arg_count: 4,
    },
    ExportEntry {
        ordinal: 5,
        name: "X3DAudioCalculate",
        calling_convention: "cdecl",
        arg_count: 5,
    },
    ExportEntry {
        ordinal: 6,
        name: "X3DAudioInitialize",
        calling_convention: "cdecl",
        arg_count: 3,
    },
    ExportEntry {
        ordinal: 7,
        name: "XAudio2CreateWithVersionInfo",
        calling_convention: "stdcall",
        arg_count: 4,
    },
];

pub fn find_by_name(name: &str) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.name == name)
}

pub fn find_by_ordinal(ordinal: u16) -> Option<&'static ExportEntry> {
    EXPORTS.iter().find(|entry| entry.ordinal == ordinal)
}
