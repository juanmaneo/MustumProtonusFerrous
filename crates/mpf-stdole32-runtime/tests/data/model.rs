//! Independent IDL model: std_ole_v1.idl at the audited Wine pin, not the emitter.
//! Wire quirks are explicit: SLTG_DoElem supplies FIN, record offsets are zero,
//! record sizes are 16/28/24, and only FUNCDESC.oVft scales with the caller ABI.
use std::fmt::Write;

pub fn com(pointer_bytes: usize) -> String {
    let mut out = String::from("library guid=00020430-0000-0000-c000-000000000046 lcid=0 syskind=1 version=1.0 flags=1 count=6 name=stdole doc=OLE Automation help=0 file=-\n");
    let types = [
        (
            "GUID",
            "00000000-0000-0000-0000-000000000000",
            1,
            16,
            0,
            4,
            0,
            0,
        ),
        (
            "DISPPARAMS",
            "00000000-0000-0000-0000-000000000000",
            1,
            28,
            0,
            4,
            0,
            0,
        ),
        (
            "EXCEPINFO",
            "00000000-0000-0000-0000-000000000000",
            1,
            24,
            0,
            9,
            0,
            0,
        ),
        (
            "IUnknown",
            "00000000-0000-0000-c000-000000000046",
            3,
            4,
            12,
            0,
            3,
            0,
        ),
        (
            "IDispatch",
            "00020400-0000-0000-c000-000000000046",
            3,
            4,
            28,
            0,
            4,
            1,
        ),
        (
            "IEnumVARIANT",
            "00020404-0000-0000-c000-000000000046",
            3,
            4,
            28,
            0,
            4,
            1,
        ),
    ];
    let vars: &[&[(&str, &str)]] = &[
        &[
            ("Data1", "19"),
            ("Data2", "18"),
            ("Data3", "18"),
            ("Data4", "array(8@0;17)"),
        ],
        &[
            ("rgvarg", "ptr(12)"),
            ("rgdispidNamedArgs", "ptr(3)"),
            ("cArgs", "23"),
            ("cNamedArgs", "23"),
        ],
        &[
            ("wCode", "18"),
            ("wReserved", "18"),
            ("bstrSource", "8"),
            ("bstrDescription", "8"),
            ("bstrHelpFile", "8"),
            ("dwHelpContext", "19"),
            ("pvReserved", "ptr(24)"),
            ("pfnDeferredFillIn", "ptr(24)"),
            ("scode", "10"),
        ],
    ];
    type Param = (&'static str, u8, &'static str);
    type Func = (&'static str, &'static str, &'static [Param]);
    let funcs: &[&[Func]] = &[
        &[
            (
                "QueryInterface",
                "25",
                &[
                    ("riid", 1, "ptr(user(0:GUID))"),
                    ("ppvObj", 2, "ptr(ptr(24))"),
                ],
            ),
            ("AddRef", "19", &[]),
            ("Release", "19", &[]),
        ],
        &[
            ("GetTypeInfoCount", "25", &[("pctinfo", 2, "ptr(23)")]),
            (
                "GetTypeInfo",
                "25",
                &[
                    ("itinfo", 1, "23"),
                    ("lcid", 1, "19"),
                    ("pptinfo", 2, "ptr(ptr(24))"),
                ],
            ),
            (
                "GetIDsOfNames",
                "25",
                &[
                    ("riid", 1, "ptr(user(0:GUID))"),
                    ("rgszNames", 1, "ptr(ptr(16))"),
                    ("cNames", 1, "23"),
                    ("lcid", 1, "19"),
                    ("rgdispid", 2, "ptr(3)"),
                ],
            ),
            (
                "Invoke",
                "25",
                &[
                    ("dispidMember", 1, "3"),
                    ("riid", 1, "ptr(user(0:GUID))"),
                    ("lcid", 1, "19"),
                    ("wFlags", 1, "18"),
                    ("pdispparams", 1, "ptr(user(1:DISPPARAMS))"),
                    ("pvarResult", 2, "ptr(12)"),
                    ("pexcepinfo", 2, "ptr(user(2:EXCEPINFO))"),
                    ("puArgErr", 2, "ptr(23)"),
                ],
            ),
        ],
        &[
            (
                "Next",
                "25",
                &[
                    ("celt", 1, "19"),
                    ("rgvar", 1, "ptr(12)"),
                    ("pceltFetched", 2, "ptr(19)"),
                ],
            ),
            ("Skip", "25", &[("celt", 1, "19")]),
            ("Reset", "25", &[]),
            (
                "Clone",
                "25",
                &[("ppenum", 2, "ptr(ptr(user(5:IEnumVARIANT)))")],
            ),
        ],
    ];
    for (i, (name, guid, kind, size, vft, nv, nf, ni)) in types.iter().enumerate() {
        writeln!(out, "type index={i} name={name} guid={guid} kind={kind} size={size} align=4 vft={vft} vars={nv} funcs={nf} impls={ni} flags=0 version=0.0 lcid=0").unwrap();
        if *ni != 0 {
            writeln!(out, "parent type={i} name=IUnknown index=3 flags=0").unwrap();
        }
        if i < 3 {
            for (v, (name, desc)) in vars[i].iter().enumerate() {
                writeln!(out, "var type={i} index={v} name={name} memid={:08x} kind=0 offset=0 flags=0 paramflags=1 desc={desc}", 0x40000000 + v).unwrap();
            }
        } else {
            for (f, (name, ret, params)) in funcs[i - 3].iter().enumerate() {
                let id = if i == 3 { 0x60000000 } else { 0x60010000 } + f;
                let slot = if i == 3 { f } else { f + 3 };
                let restricted = usize::from(i != 5);
                writeln!(out, "func type={i} index={f} name={name} memid={id:08x} kind=1 invoke=1 call=4 flags={restricted} params={} optional=0 scodes=0 vft={} retflags=1 ret={ret}", params.len(), slot * pointer_bytes).unwrap();
                for (p, (name, flags, desc)) in params.iter().enumerate() {
                    writeln!(
                        out,
                        "param type={i} func={f} index={p} name={name} flags={flags} desc={desc}"
                    )
                    .unwrap();
                }
            }
        }
    }
    out.push_str("com complete types=6 vars=17 funcs=11 params=24 cache=1 released=1\n");
    out
}

pub fn registry() -> Vec<u8> {
    // register.c's output(), using four spaces per indentation level, no NUL.
    let lines = [
        (0, "HKCR"),
        (0, "{"),
        (1, "NoRemove Typelib"),
        (1, "{"),
        (2, "NoRemove '{00020430-0000-0000-C000-000000000046}'"),
        (2, "{"),
        (3, "'1.0' = s 'OLE Automation'"),
        (3, "{"),
        (4, "'0' { win32 = s '%MODULE%' }"),
        (4, "FLAGS = s '1'"),
        (3, "}"),
        (2, "}"),
        (1, "}"),
        (1, "NoRemove Interface"),
        (1, "{"),
        (1, "}"),
        (1, "NoRemove CLSID"),
        (1, "{"),
        (1, "}"),
        (0, "}"),
    ];
    lines
        .iter()
        .map(|(indent, line)| format!("{}{line}\n", "    ".repeat(*indent)))
        .collect::<String>()
        .into_bytes()
}
fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}
fn block(key: &str, kind: u16, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0; 6];
    b[2..4].copy_from_slice(
        &((if kind == 1 {
            value.len() / 2
        } else {
            value.len()
        }) as u16)
            .to_le_bytes(),
    );
    b[4..6].copy_from_slice(&kind.to_le_bytes());
    b.extend(utf16(key));
    while !b.len().is_multiple_of(4) {
        b.push(0);
    }
    b.extend(value);
    for child in children {
        while !b.len().is_multiple_of(4) {
            b.push(0);
        }
        b.extend(child);
    }
    if !children.is_empty() {
        while !b.len().is_multiple_of(4) {
            b.push(0);
        }
    }
    let len = b.len() as u16;
    b[..2].copy_from_slice(&len.to_le_bytes());
    b
}
pub fn version() -> Vec<u8> {
    let strings = [
        ("CompanyName", "Microsoft Corporation"), ("FileDescription", "Wine stdole32"),
        ("FileVersion", "10.0.19045.5796"), ("InternalName", "stdole32.tlb"),
        ("LegalCopyright", "Copyright (c) 1993-2026 the Wine project authors (see the file AUTHORS for a complete list)"),
        ("OriginalFilename", "stdole32.tlb"), ("ProductName", "Wine 11.22"), ("ProductVersion", "10.0.19045.5796"),
    ].iter().map(|(k,v)| block(k, 1, &utf16(v), &[])).collect::<Vec<_>>();
    let fixed: [u32; 13] = [
        0xfeef04bd, 0x10000, 0xa0000, 0x4a6516a4, 0xa0000, 0x4a6516a4, 0x3f, 0, 0x40004, 2, 0, 0, 0,
    ];
    block(
        "VS_VERSION_INFO",
        0,
        &fixed
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect::<Vec<_>>(),
        &[
            block(
                "StringFileInfo",
                0,
                &[],
                &[block("040904B0", 0, &[], &strings)],
            ),
            block(
                "VarFileInfo",
                0,
                &[],
                &[block("Translation", 0, &[9, 4, 0xb0, 4], &[])],
            ),
        ],
    )
}

#[test]
fn model_has_exact_idl_inventory_and_abi_scaling() {
    let a = com(4);
    let b = com(8);
    for (prefix, count) in [
        ("type ", 6),
        ("var ", 17),
        ("func ", 11),
        ("param ", 24),
        ("parent ", 2),
    ] {
        assert_eq!(a.lines().filter(|l| l.starts_with(prefix)).count(), count);
    }
    assert!(a.contains("scodes=0 vft=24 retflags=1 ret=25"));
    assert!(b.contains("scodes=0 vft=48 retflags=1 ret=25"));
    assert_eq!(registry().len(), 328);
    assert_eq!(version().len(), 900);
}
