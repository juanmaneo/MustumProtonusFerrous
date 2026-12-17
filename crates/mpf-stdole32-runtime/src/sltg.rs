// SPDX-License-Identifier: LGPL-2.1-or-later
// SLTG serialization derived from Wine tools/widl/write_sltg.c:
// Copyright 2015,2016 Dmitry Timoshkov
// IDL model derived from dlls/stdole32.tlb/std_ole_v1.idl:
// Copyright (C) 2003 Robert Shearman; 2005 Huw Davies
// Reference commit: 9f8c4ae4d35c7ff4153267aba9618c026f5f5583.
//
// This library is free software; you can redistribute it and/or modify it under
// the terms of the GNU Lesser General Public License as published by the Free
// Software Foundation; either version 2.1 of the License, or any later version.
// This library is distributed without any warranty; without even the implied
// warranty of merchantability or fitness for a particular purpose. See the GNU
// Lesser General Public License for more details.

const NONE: u16 = 0xffff;
const NO_CONTEXT: u16 = 0xfffe;
const POINTER_SIZE: u16 = 4;
const TYPE_HEADER_SIZE: usize = 34;
const VARIABLE_SIZE: usize = 20;
const FUNCTION_SIZE: usize = 24;
const IMPLEMENTATION_SIZE: usize = 22;
const COMPACT_POINTER: u16 = 0x0e00;
const EXPLICIT_POINTER: u16 = 0x041a;
const VT_CARRAY: u16 = 28;
const VT_USERDEFINED: u16 = 29;
const LIBRARY_NAME: &str = "stdole";
const HELPSTRING: &str = "OLE Automation";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

impl Guid {
    const ZERO: Self = Self {
        data1: 0,
        data2: 0,
        data3: 0,
        data4: [0; 8],
    };

    const fn ole(data1: u32) -> Self {
        Self {
            data1,
            data2: 0,
            data3: 0,
            data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
        }
    }

    fn write(self, out: &mut Bytes) {
        out.dword(self.data1);
        out.word(self.data2);
        out.word(self.data3);
        out.extend(&self.data4);
    }
}

const CONTAINER_GUID: Guid = Guid::ole(0x0002_04ff);
const LIBRARY_GUID: Guid = Guid::ole(0x0002_0430);

/// Builtin names are recognized before their typedef's underlying pointer type.
/// The alias identity still matters to is_ptr(ref) in write_var_desc().
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
enum Scalar {
    I4 = 3,
    Bstr = 8,
    Scode = 10,
    Variant = 12,
    I1 = 16,
    Ui1 = 17,
    Ui2 = 18,
    Ui4 = 19,
    Uint = 23,
    Void = 24,
    Hresult = 25,
}

impl Scalar {
    fn element_size(self) -> u16 {
        match self {
            Self::I1 | Self::Ui1 => 1,
            Self::Ui2 => 2,
            Self::I4 | Self::Ui4 | Self::Uint | Self::Bstr | Self::Scode | Self::Hresult => 4,
            Self::Variant => 16,
            Self::Void => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
enum TypeId {
    Guid,
    DispParams,
    ExcepInfo,
    Unknown,
    Dispatch,
    EnumVariant,
}

impl TypeId {
    const ALL: [Self; 6] = [
        Self::Guid,
        Self::DispParams,
        Self::ExcepInfo,
        Self::Unknown,
        Self::Dispatch,
        Self::EnumVariant,
    ];

    fn info(self) -> &'static TypeInfo {
        &TYPES[self as usize]
    }
}

/// Deliberately only the type constructors used by this pinned library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Type {
    Value(Scalar),
    Pointer(&'static Type),
    Array { element: Scalar, count: u32 },
    User(TypeId),
}

impl Type {
    fn is_idl_pointer(self) -> bool {
        matches!(
            self,
            Self::Pointer(_) | Self::Value(Scalar::Bstr | Scalar::Variant)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Direction {
    In,
    Out,
}

impl Direction {
    fn bits(self) -> u16 {
        match self {
            Self::In => 0,
            Self::Out => 0x4000,
        }
    }
}

struct Field {
    name: &'static str,
    ty: Type,
}

struct Parameter {
    name: &'static str,
    ty: Type,
    direction: Direction,
}

struct Method {
    name: &'static str,
    result: Scalar,
    restricted: bool,
    parameters: &'static [Parameter],
}

enum Body {
    Record(&'static [Field]),
    Interface {
        parent: Option<TypeId>,
        methods: &'static [Method],
    },
}

struct TypeInfo {
    name: &'static str,
    guid: Guid,
    body: Body,
}

impl TypeInfo {
    fn kind(&self) -> u16 {
        match self.body {
            Body::Record(_) => 1,
            Body::Interface { .. } => 3,
        }
    }
}

const fn field(name: &'static str, ty: Type) -> Field {
    Field { name, ty }
}

const fn input(name: &'static str, ty: Type) -> Parameter {
    Parameter {
        name,
        ty,
        direction: Direction::In,
    }
}

const fn output(name: &'static str, ty: Type) -> Parameter {
    Parameter {
        name,
        ty,
        direction: Direction::Out,
    }
}

const fn method(
    name: &'static str,
    result: Scalar,
    restricted: bool,
    parameters: &'static [Parameter],
) -> Method {
    Method {
        name,
        result,
        restricted,
        parameters,
    }
}

use Scalar::{Bstr, Hresult, Scode, Ui1, Ui2, Ui4, Uint, Variant, Void, I1, I4};
use Type::{Array, Pointer, User, Value};

// Declaration order is public type-index order in the old-TLB writer. The four
// intrinsic typedefs do not create type infos; the three record typedefs do.
const TYPES: [TypeInfo; 6] = [
    TypeInfo {
        name: "GUID",
        guid: Guid::ZERO,
        body: Body::Record(&[
            field("Data1", Value(Ui4)),
            field("Data2", Value(Ui2)),
            field("Data3", Value(Ui2)),
            field(
                "Data4",
                Array {
                    element: Ui1,
                    count: 8,
                },
            ),
        ]),
    },
    TypeInfo {
        name: "DISPPARAMS",
        guid: Guid::ZERO,
        body: Body::Record(&[
            field("rgvarg", Pointer(&Value(Variant))),
            field("rgdispidNamedArgs", Pointer(&Value(I4))),
            field("cArgs", Value(Uint)),
            field("cNamedArgs", Value(Uint)),
        ]),
    },
    TypeInfo {
        name: "EXCEPINFO",
        guid: Guid::ZERO,
        body: Body::Record(&[
            field("wCode", Value(Ui2)),
            field("wReserved", Value(Ui2)),
            field("bstrSource", Value(Bstr)),
            field("bstrDescription", Value(Bstr)),
            field("bstrHelpFile", Value(Bstr)),
            field("dwHelpContext", Value(Ui4)),
            field("pvReserved", Pointer(&Value(Void))),
            field("pfnDeferredFillIn", Pointer(&Value(Void))),
            field("scode", Value(Scode)),
        ]),
    },
    TypeInfo {
        name: "IUnknown",
        guid: Guid::ole(0),
        body: Body::Interface {
            parent: None,
            methods: &[
                method(
                    "QueryInterface",
                    Hresult,
                    true,
                    &[
                        input("riid", Pointer(&User(TypeId::Guid))),
                        output("ppvObj", Pointer(&Pointer(&Value(Void)))),
                    ],
                ),
                method("AddRef", Ui4, true, &[]),
                method("Release", Ui4, true, &[]),
            ],
        },
    },
    TypeInfo {
        name: "IDispatch",
        guid: Guid::ole(0x0002_0400),
        body: Body::Interface {
            parent: Some(TypeId::Unknown),
            methods: &[
                method(
                    "GetTypeInfoCount",
                    Hresult,
                    true,
                    &[output("pctinfo", Pointer(&Value(Uint)))],
                ),
                method(
                    "GetTypeInfo",
                    Hresult,
                    true,
                    &[
                        input("itinfo", Value(Uint)),
                        input("lcid", Value(Ui4)),
                        output("pptinfo", Pointer(&Pointer(&Value(Void)))),
                    ],
                ),
                method(
                    "GetIDsOfNames",
                    Hresult,
                    true,
                    &[
                        input("riid", Pointer(&User(TypeId::Guid))),
                        input("rgszNames", Pointer(&Pointer(&Value(I1)))),
                        input("cNames", Value(Uint)),
                        input("lcid", Value(Ui4)),
                        output("rgdispid", Pointer(&Value(I4))),
                    ],
                ),
                method(
                    "Invoke",
                    Hresult,
                    true,
                    &[
                        input("dispidMember", Value(I4)),
                        input("riid", Pointer(&User(TypeId::Guid))),
                        input("lcid", Value(Ui4)),
                        input("wFlags", Value(Ui2)),
                        input("pdispparams", Pointer(&User(TypeId::DispParams))),
                        output("pvarResult", Pointer(&Value(Variant))),
                        output("pexcepinfo", Pointer(&User(TypeId::ExcepInfo))),
                        output("puArgErr", Pointer(&Value(Uint))),
                    ],
                ),
            ],
        },
    },
    TypeInfo {
        name: "IEnumVARIANT",
        guid: Guid::ole(0x0002_0404),
        body: Body::Interface {
            parent: Some(TypeId::Unknown),
            methods: &[
                method(
                    "Next",
                    Hresult,
                    false,
                    &[
                        input("celt", Value(Ui4)),
                        input("rgvar", Pointer(&Value(Variant))),
                        output("pceltFetched", Pointer(&Value(Ui4))),
                    ],
                ),
                method("Skip", Hresult, false, &[input("celt", Value(Ui4))]),
                method("Reset", Hresult, false, &[]),
                method(
                    "Clone",
                    Hresult,
                    false,
                    &[output(
                        "ppenum",
                        Pointer(&Pointer(&User(TypeId::EnumVariant))),
                    )],
                ),
            ],
        },
    },
];

#[derive(Default)]
struct Bytes(Vec<u8>);

impl Bytes {
    fn len(&self) -> usize {
        self.0.len()
    }
    fn byte(&mut self, value: u8) {
        self.0.push(value);
    }
    fn word(&mut self, value: u16) {
        self.extend(&value.to_le_bytes());
    }
    fn dword(&mut self, value: u32) {
        self.extend(&value.to_le_bytes());
    }
    fn extend(&mut self, data: &[u8]) {
        self.0.extend_from_slice(data);
    }
    fn fill(&mut self, value: u8, count: usize) {
        self.0.resize(self.len() + count, value);
    }
    fn words(&mut self, values: &[u16]) {
        for &value in values {
            self.word(value);
        }
    }
    fn counted(&mut self, value: &str) {
        self.word(word(value.len()));
        self.extend(value.as_bytes());
    }
    fn patch_dword(&mut self, at: usize, value: usize) {
        self.0[at..at + 4].copy_from_slice(&dword(value).to_le_bytes());
    }
}

// All sizes come from a closed constant model, not caller-supplied IDL. Keep
// narrowing checked so a future model expansion cannot silently wrap offsets.
fn word(value: usize) -> u16 {
    u16::try_from(value).expect("fixed SLTG model exceeds a WORD")
}
fn dword(value: usize) -> u32 {
    u32::try_from(value).expect("fixed SLTG model exceeds a DWORD")
}

#[derive(Default)]
struct Names(Bytes);

impl Names {
    /// WIDL add_name(): no deduplication; unusual near-32-byte-boundary rounding.
    fn add(&mut self, name: &str) -> u16 {
        let offset = self.0.len();
        let end = offset + 8 + name.len() + 1;
        let aligned = (end + 31) & !31;
        let size = if aligned - end < 4 {
            aligned
        } else {
            (end + 1) & !1
        };
        self.0.fill(0xff, 8);
        self.0.extend(name.as_bytes());
        self.0.byte(0);
        // Unlike upstream realloc + strcpy, initialize every alignment byte.
        self.0 .0.resize(size, 0);
        word(offset)
    }
}

fn local_href(refs: &mut Vec<TypeId>, id: TypeId) -> u16 {
    let index = refs.iter().position(|&r| r == id).unwrap_or_else(|| {
        refs.push(id);
        refs.len() - 1
    });
    word(index * 4)
}

struct Description {
    bytes: Bytes,
    offset: u16,
    instance_size: u16,
}

impl Description {
    fn indirect(&self) -> bool {
        self.bytes.len() > 2
    }
    fn inline_word(&self) -> u16 {
        assert!(!self.indirect());
        u16::from_le_bytes(self.bytes.0[..2].try_into().unwrap())
    }
}

fn describe(ty: Type, parameter_flags: u16, base: usize, refs: &mut Vec<TypeId>) -> Description {
    fn write(
        out: &mut Bytes,
        ty: Type,
        parameter_flags: u16,
        modifier: u16,
        base: usize,
        refs: &mut Vec<TypeId>,
    ) -> (u16, u16) {
        let offset = word(out.len());
        match ty {
            Value(vt) => {
                out.word(vt as u16 | parameter_flags | modifier);
                (offset, vt.element_size())
            }
            Pointer(target) => {
                let size = if target.is_idl_pointer() {
                    out.word(EXPLICIT_POINTER | parameter_flags);
                    write(out, *target, 0, 0, base, refs).1
                } else {
                    write(out, *target, parameter_flags, COMPACT_POINTER, base, refs).1
                };
                // Source oddity: accumulated instance size is the referent's
                // element size, not 4. In particular void* adds 0, VARIANT* 16.
                (offset, size)
            }
            User(id) => {
                out.word(VT_USERDEFINED | parameter_flags | modifier);
                out.word(local_href(refs, id));
                (offset, 0)
            }
            Array { element, count } => {
                out.words(&[1, 4]); // cDims, FADF_EMBEDDED
                out.dword(u32::from(element.element_size()));
                out.dword(0); // cLocks
                out.dword(0); // Win32 pvData, even in an x64 wrapper
                out.dword(count);
                out.dword(0); // lLbound
                let descriptor_offset = word(out.len());
                out.words(&[VT_CARRAY, word(base + usize::from(offset)), element as u16]);
                let size = u16::try_from(u32::from(element.element_size()) * count)
                    .expect("fixed SLTG array exceeds a WORD");
                (descriptor_offset, size)
            }
        }
    }
    let mut bytes = Bytes::default();
    let (offset, instance_size) = write(&mut bytes, ty, parameter_flags, 0, base, refs);
    Description {
        bytes,
        offset,
        instance_size,
    }
}

struct Tail {
    functions: u16,
    variables: u16,
    implementations: u16,
    function_offset: u16,
    variable_offset: u16,
    implementation_offset: u16,
    function_bytes: u16,
    variable_bytes: u16,
    implementation_bytes: u16,
    instance_size: u16,
    alignment: u16,
    res24: u16,
    res26: u16,
    vtable_size: u16,
    type_bytes: u16,
}

impl Default for Tail {
    fn default() -> Self {
        Self {
            functions: 0,
            variables: 0,
            implementations: 0,
            function_offset: NONE,
            variable_offset: NONE,
            implementation_offset: NONE,
            function_bytes: NONE,
            variable_bytes: NONE,
            implementation_bytes: NONE,
            instance_size: 0,
            alignment: 4,
            res24: NONE,
            res26: NONE,
            vtable_size: 0,
            type_bytes: 0,
        }
    }
}

impl Tail {
    fn write(&self, out: &mut Bytes) {
        out.words(&[
            self.functions,
            self.variables,
            self.implementations,
            0,
            self.function_offset,
            self.variable_offset,
            self.implementation_offset,
            self.function_bytes,
            self.variable_bytes,
            self.implementation_bytes,
            NONE,
            NONE,
            0,
            0,
            0,
            0,
            self.instance_size,
            self.alignment,
            self.res24,
            self.res26,
            self.vtable_size,
            NONE,
            NONE,
            NONE,
            NONE,
            0,
            self.type_bytes,
        ]);
    }
}

fn href_table(refs: &[TypeId]) -> Bytes {
    let mut out = Bytes::default();
    if refs.is_empty() {
        return out;
    }
    out.extend(&[0xdf, 0]);
    out.fill(0xff, 0x42);
    out.dword(dword(refs.len() * 8));
    out.fill(0xff, refs.len() * 8);
    out.word(NONE);
    out.byte(1);
    out.dword(0);
    for &id in refs {
        out.counted(&format!("*\\Rffff*#{:x}", id as u16));
    }
    out.byte(0xdf);
    out
}

fn type_block(kind: u16, refs: &[TypeId], group: &Bytes, tail: &Tail) -> Bytes {
    let hrefs = href_table(refs);
    let mut out = Bytes::default();
    out.word(0x0501);
    out.dword(if refs.is_empty() {
        u32::MAX
    } else {
        dword(TYPE_HEADER_SIZE)
    });
    out.dword(u32::MAX);
    out.dword(dword(TYPE_HEADER_SIZE + hrefs.len()));
    out.dword(u32::MAX);
    out.dword(0); // type version 0.0
    out.dword(0xfffe_0000);
    out.extend(&[2, 0, 2, u8::try_from(kind).unwrap()]); // WIDL leaves TYPEFLAGS zero
    out.dword(0);
    out.extend(&hrefs.0);
    out.words(&[1, NONE]);
    out.byte(1);
    out.dword(dword(group.len()));
    out.extend(&group.0);
    tail.write(&mut out);
    out
}

fn record(fields: &[Field], names: &mut Names) -> Bytes {
    let mut refs = Vec::new();
    let mut indirect_size = 0;
    let mut instance_size = 0;
    let descriptions: Vec<_> = fields
        .iter()
        .enumerate()
        .map(|(i, field)| {
            let base = indirect_size + (i + 1) * VARIABLE_SIZE;
            let desc = describe(field.ty, 0, base, &mut refs);
            if desc.indirect() {
                indirect_size += desc.bytes.len();
            }
            instance_size += desc.instance_size;
            desc
        })
        .collect();
    let mut group = Bytes::default();
    let mut variable_bytes = 0;
    for (i, (field, desc)) in fields.iter().zip(&descriptions).enumerate() {
        let after_record = group.len() + VARIABLE_SIZE;
        let next = after_record + if desc.indirect() { desc.bytes.len() } else { 0 };
        group.byte(0x2a);
        group.byte(if desc.indirect() { 0 } else { 2 });
        group.word(if i + 1 == fields.len() {
            NONE
        } else {
            word(next)
        });
        group.word(names.add(field.name));
        group.word(0); // WIDL emits zero oInst for every record field
        group.word(if desc.indirect() {
            variable_bytes = word(after_record + usize::from(desc.offset));
            variable_bytes
        } else {
            desc.inline_word()
        });
        group.dword(0x4000_0000 + dword(i));
        group.words(&[NO_CONTEXT, NONE, 0]);
        if desc.indirect() {
            group.extend(&desc.bytes.0);
        }
    }
    let tail = Tail {
        variables: word(fields.len()),
        variable_offset: 0,
        // This is the last indirect descriptor's offset, NOT total bytes.
        variable_bytes,
        instance_size,
        type_bytes: word(group.len()),
        ..Tail::default()
    };
    type_block(1, &refs, &group, &tail)
}

fn inheritance(mut parent: Option<TypeId>) -> (usize, usize) {
    let (mut level, mut count) = (0, 0);
    while let Some(id) = parent {
        let Body::Interface {
            parent: next,
            methods,
        } = &id.info().body
        else {
            unreachable!("fixed model has a non-interface parent")
        };
        level += 1;
        count += methods.len();
        parent = *next;
    }
    (level, count)
}

fn write_method(
    group: &mut Bytes,
    method: &Method,
    index: usize,
    dispid: u32,
    last: bool,
    names: &mut Names,
    refs: &mut Vec<TypeId>,
) {
    let base = group.len();
    let mut argument_end = base + FUNCTION_SIZE + 4 * method.parameters.len();
    let descriptions: Vec<_> = method
        .parameters
        .iter()
        .map(|parameter| {
            let desc = describe(parameter.ty, parameter.direction.bits(), argument_end, refs);
            if desc.indirect() {
                argument_end += desc.bytes.len();
            }
            desc
        })
        .collect();
    group.extend(&[0x6c, 0x12]); // flags present; INVOKE_FUNC
    group.word(if last { NONE } else { word(argument_end) });
    group.word(names.add(method.name));
    group.dword(dispid);
    group.words(&[NO_CONTEXT, NONE]);
    group.word(if method.parameters.is_empty() {
        NONE
    } else {
        word(base + FUNCTION_SIZE)
    });
    group.byte((u8::try_from(method.parameters.len()).unwrap() << 3) | 4); // CC_STDCALL
    group.byte(0x80); // model has only inline primitive results, no optional params
    group.word(method.result as u16);
    group.word(word(index) * POINTER_SIZE);
    group.word(u16::from(method.restricted));
    let mut offset = base + FUNCTION_SIZE + 4 * method.parameters.len();
    for (parameter, desc) in method.parameters.iter().zip(&descriptions) {
        let name = names.add(parameter.name);
        group.word(name | u16::from(!desc.indirect()));
        group.word(if desc.indirect() {
            let value = word(offset + usize::from(desc.offset));
            offset += desc.bytes.len();
            value
        } else {
            desc.inline_word()
        });
    }
    for desc in &descriptions {
        if desc.indirect() {
            group.extend(&desc.bytes.0);
        }
    }
    assert_eq!(group.len(), argument_end);
}

fn interface(parent: Option<TypeId>, methods: &[Method], names: &mut Names) -> Bytes {
    let mut refs = Vec::new();
    let mut group = Bytes::default();
    if let Some(parent) = parent {
        let href = local_href(&mut refs, parent);
        group.words(&[0x004a, NONE, NONE]);
        group.extend(&[0, 0x80]);
        group.words(&[0x0012, href, 0x4001, NO_CONTEXT, NONE, 0x001d, 0]);
        assert_eq!(group.len(), IMPLEMENTATION_SIZE);
    }
    let start = group.len();
    let (level, inherited) = inheritance(parent);
    for (i, method) in methods.iter().enumerate() {
        write_method(
            &mut group,
            method,
            inherited + i,
            0x6000_0000 | (dword(level) << 16) | dword(i),
            i + 1 == methods.len(),
            names,
            &mut refs,
        );
    }
    let tail = Tail {
        functions: word(methods.len()),
        implementations: u16::from(parent.is_some()),
        function_offset: word(start),
        function_bytes: word(group.len() - start),
        implementation_offset: if parent.is_some() { 0 } else { NONE },
        implementation_bytes: if parent.is_some() { 0 } else { NONE },
        instance_size: POINTER_SIZE,
        alignment: POINTER_SIZE,
        vtable_size: word(inherited + methods.len()) * POINTER_SIZE,
        res24: 0,
        res26: 0,
        type_bytes: word(group.len()),
        ..Tail::default()
    };
    type_block(3, &refs, &group, &tail)
}

fn index_name(index: usize, alternate: bool) -> String {
    // Six types use only the first character of WIDL's counter (B..M).
    let mut name = [b'A'; 10];
    name[0] = b'B' + u8::try_from(index * 2).unwrap() + u8::from(alternate);
    String::from_utf8(name.to_vec()).unwrap()
}

fn type_metadata(out: &mut Bytes, info: &TypeInfo, index: usize, name: u16) {
    out.counted(&index_name(index, false));
    out.counted(&index_name(index, true));
    out.words(&[NONE, name, 0, NONE]);
    out.dword(0);
    out.word(NONE);
    info.guid.write(out);
    out.word(info.kind());
}

fn library(names: &Names, metadata: &Bytes, name: u16) -> Bytes {
    let mut out = Bytes::default();
    out.words(&[0x51cc, 3, name, NONE]);
    out.counted(HELPSTRING);
    out.word(NONE); // no helpfile
    out.dword(0); // helpcontext
    out.words(&[1, 0x0409]); // SYS_WIN32, raw LCID (reader exposes LCID 0)
    out.dword(0);
    out.word(1); // LIBFLAG_FRESTRICTED
    out.dword(1); // version 1.0, low WORD is major
    LIBRARY_GUID.write(&mut out);
    out.fill(0xff, 0x40);
    out.word(word(TYPES.len()));
    out.extend(&metadata.0);
    let name_table_pointer = out.len();
    out.dword(0);
    out.fill(0, 6); // dummy help compression data
    let name_table_offset = out.len();
    out.patch_dword(name_table_pointer, name_table_offset);
    out.words(&[NONE, 1, 2, 0xff00, NONE, NONE]);
    out.fill(0xff, 0x200); // dummy hash table
    out.dword(dword(names.0.len()));
    out.extend(&names.0 .0);
    // sltg_write_remainder(): fixed format data, not a timestamp/random GUID.
    out.dword(0x01ff_ff01);
    out.dword(0);
    out.words(&[1, NO_CONTEXT, 0x0a03, 0, NONE, NONE]);
    CONTAINER_GUID.write(&mut out);
    out.dword(8);
    out.extend(b"TYPELIB\0");
    out.words(&[NONE, NONE, 0x0200, 0, 0, 0]);
    out.dword(0x71b2_39f4);
    out.fill(0, 12);
    out
}

pub(super) fn generate() -> Vec<u8> {
    let mut names = Names::default();
    let library_name = names.add(LIBRARY_NAME);
    let mut metadata = Bytes::default();
    let mut blocks = Vec::new();
    let mut index = Bytes::default();
    index.extend(b"\x01CompObj\0dir\0");
    let mut index_offsets = Vec::new();
    for id in TypeId::ALL {
        let i = id as usize;
        let info = id.info();
        let name = names.add(info.name);
        type_metadata(&mut metadata, info, i, name);
        let block = match &info.body {
            Body::Record(fields) => record(fields, &mut names),
            Body::Interface { parent, methods } => interface(*parent, methods, &mut names),
        };
        index_offsets.push(word(index.len()));
        index.extend(index_name(i, false).as_bytes());
        index.byte(0);
        blocks.push(block);
    }
    let library = library(&names, &metadata, library_name);
    let mut out = Bytes::default();
    out.dword(0x4754_4c53);
    out.words(&[word(blocks.len() + 2), 9, word(index.len()), 1]);
    CONTAINER_GUID.write(&mut out);
    out.dword(0x44);
    out.dword(0xffff_0000);
    for (i, block) in blocks.iter().enumerate() {
        out.dword(dword(block.len()));
        out.words(&[index_offsets[i], word(i + 2)]);
    }
    // The final 68 trailer bytes exist in the file but are excluded from the
    // last entry's length, exactly as sltg_write_header() calculates it.
    out.dword(dword(library.len() - 68));
    out.words(&[9, 0]); // "dir", end of block chain
    out.extend(&index.0);
    out.fill(0, 9);
    for block in blocks {
        out.extend(&block.0);
    }
    out.extend(&library.0);
    out.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{IDL_SOURCE, POTENTIALLY_UNINITIALIZED_NAME_PADDING, TYPELIB_SIZE, WINE_COMMIT};

    // Independent reader based on the SLTG layouts and oleaut32 reader, not
    // serializer structs. Every slice/descriptor is bounded by its owning block.
    fn h(data: &[u8], at: usize) -> u16 {
        u16::from_le_bytes(data[at..at + 2].try_into().unwrap())
    }
    fn d(data: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(data[at..at + 4].try_into().unwrap())
    }
    fn cstr(data: &[u8], at: usize) -> &str {
        let end = data[at..].iter().position(|&b| b == 0).unwrap() + at;
        std::str::from_utf8(&data[at..end]).unwrap()
    }
    fn counted<'a>(data: &'a [u8], cursor: &mut usize) -> &'a str {
        let len = usize::from(h(data, *cursor));
        let at = *cursor + 2;
        *cursor = at + len;
        std::str::from_utf8(&data[at..at + len]).unwrap()
    }
    fn ole_guid(data1: u32) -> Vec<u8> {
        let mut bytes = data1.to_le_bytes().to_vec();
        bytes.extend_from_slice(&[0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
        bytes
    }

    struct Entry {
        start: usize,
        length: usize,
        index: u16,
        next: u16,
    }
    struct Metadata<'a> {
        index: &'a str,
        alternate: &'a str,
        rest: &'a [u8],
    }
    struct View<'a> {
        data: &'a [u8],
        entries: Vec<Entry>,
        index_start: usize,
        library: usize,
        metadata: Vec<Metadata<'a>>,
        name_header: usize,
        names_start: usize,
        names_len: usize,
    }
    struct ParsedType<'a> {
        header: &'a [u8],
        group: &'a [u8],
        tail: [u16; 27],
        refs: Vec<usize>,
    }

    impl<'a> View<'a> {
        fn parse(data: &'a [u8]) -> Self {
            let count = usize::from(h(data, 4)) - 1;
            let index_start = 36 + count * 8;
            let mut start = index_start + usize::from(h(data, 8)) + 9;
            let mut entries = Vec::new();
            for i in 0..count {
                let at = 36 + i * 8;
                let length = d(data, at) as usize;
                entries.push(Entry {
                    start,
                    length,
                    index: h(data, at + 4),
                    next: h(data, at + 6),
                });
                start += length;
            }
            let library = entries.last().unwrap().start;
            let mut at = library + 8;
            assert_eq!(counted(data, &mut at), "OLE Automation");
            assert_eq!(h(data, at), 0xffff); // absent helpfile
            at += 2 + 34 + 64;
            let count = usize::from(h(data, at));
            at += 2;
            let mut metadata = Vec::new();
            for _ in 0..count {
                let index = counted(data, &mut at);
                let alternate = counted(data, &mut at);
                let rest = &data[at..at + 32];
                at += 32;
                metadata.push(Metadata {
                    index,
                    alternate,
                    rest,
                });
            }
            let name_header = library + d(data, at) as usize;
            assert_eq!(&data[at + 4..name_header], &[0; 6]);
            let names_len = d(data, name_header + 524) as usize;
            Self {
                data,
                entries,
                index_start,
                library,
                metadata,
                name_header,
                names_start: name_header + 528,
                names_len,
            }
        }
        fn name(&self, offset: u16) -> &'a str {
            let offset = usize::from(offset);
            assert_eq!(offset & 1, 0);
            let names = &self.data[self.names_start..self.names_start + self.names_len];
            assert_eq!(&names[offset..offset + 8], &[0xff; 8]);
            cstr(names, offset + 8)
        }
        fn ty(&self, index: usize) -> ParsedType<'a> {
            let entry = &self.entries[index];
            let bytes = &self.data[entry.start..entry.start + entry.length];
            let member = d(bytes, 10) as usize;
            let header = &bytes[..34];
            let mut refs = Vec::new();
            if d(header, 2) != u32::MAX {
                let start = d(header, 2) as usize;
                assert_eq!(start, 34);
                assert_eq!(&bytes[start..start + 2], &[0xdf, 0]);
                assert_eq!(&bytes[start + 2..start + 68], &[0xff; 66]);
                let length = d(bytes, start + 68) as usize;
                assert_eq!(length % 8, 0);
                assert!(bytes[start + 72..start + 72 + length]
                    .iter()
                    .all(|&b| b == 0xff));
                let mut at = start + 72 + length;
                assert_eq!(h(bytes, at), 0xffff);
                assert_eq!(bytes[at + 2], 1);
                assert_eq!(d(bytes, at + 3), 0);
                at += 7;
                for _ in 0..length / 8 {
                    let name = counted(bytes, &mut at);
                    let index = name.strip_prefix("*\\Rffff*#").unwrap();
                    let index = usize::from_str_radix(index, 16).unwrap();
                    assert!(index < self.metadata.len());
                    refs.push(index);
                }
                assert_eq!(bytes[at], 0xdf);
                assert_eq!(at + 1, member);
            } else {
                assert_eq!(member, 34);
            }
            assert_eq!(h(bytes, member), 1);
            assert_eq!(h(bytes, member + 2), 0xffff);
            assert_eq!(bytes[member + 4], 1);
            let size = d(bytes, member + 5) as usize;
            let group = &bytes[member + 9..member + 9 + size];
            let tail_start = member + 9 + size;
            let tail = std::array::from_fn(|i| h(bytes, tail_start + i * 2));
            assert_eq!(tail_start + 54, bytes.len());
            ParsedType {
                header,
                group,
                tail,
                refs,
            }
        }
    }

    /// Decode independently using the reader's low-six-bit VARTYPE and compact
    /// pointer rules. Return the first byte after the type description.
    fn decode(group: &[u8], at: usize, refs: &[usize]) -> (String, usize) {
        let raw = h(group, at);
        let (ty, end) = match raw & 0x3f {
            26 => {
                let (inner, end) = decode(group, at + 2, refs);
                (format!("*{inner}"), end)
            }
            29 => {
                let href = usize::from(h(group, at + 2));
                assert_eq!(href % 4, 0);
                (format!("user{}", refs[href / 4]), at + 4)
            }
            28 => {
                let array = usize::from(h(group, at + 2));
                assert_eq!(h(group, array), 1);
                assert_eq!(h(group, array + 2), 4);
                assert_eq!(d(group, array + 4), 1);
                assert_eq!(d(group, array + 8), 0);
                assert_eq!(d(group, array + 12), 0);
                assert_eq!(d(group, array + 20), 0);
                let (element, end) = decode(group, at + 4, refs);
                (format!("[{}]{element}", d(group, array + 16)), end)
            }
            vt => {
                let name = match vt {
                    3 => "i4",
                    8 => "bstr",
                    10 => "error",
                    12 => "variant",
                    16 => "i1",
                    17 => "ui1",
                    18 => "ui2",
                    19 => "ui4",
                    23 => "uint",
                    24 => "void",
                    25 => "hresult",
                    _ => panic!("unexpected VARTYPE {vt}"),
                };
                (name.to_owned(), at + 2)
            }
        };
        (
            if raw & 0x0e00 == 0x0e00 {
                format!("*{ty}")
            } else {
                ty
            },
            end,
        )
    }

    #[test]
    fn exact_container_geometry_indices_and_trailer() {
        let bytes = generate();
        assert_eq!(bytes.len(), TYPELIB_SIZE);
        let view = View::parse(&bytes);
        assert_eq!(d(&bytes, 0), 0x47544c53);
        assert_eq!(
            (h(&bytes, 4), h(&bytes, 6), h(&bytes, 8), h(&bytes, 10)),
            (8, 9, 79, 1)
        );
        assert_eq!(&bytes[12..28], ole_guid(0x204ff));
        assert_eq!(d(&bytes, 28), 0x44);
        assert_eq!(d(&bytes, 32), 0xffff0000);
        let starts = [0xb4, 0x183, 0x238, 0x34d, 0x46a, 0x641, 0x7ae];
        let sizes = [207, 181, 277, 285, 471, 365, 2044];
        let indices = [13, 24, 35, 46, 57, 68, 9];
        for (i, entry) in view.entries.iter().enumerate() {
            assert_eq!(
                (entry.start, entry.length, entry.index),
                (starts[i], sizes[i], indices[i])
            );
            assert_eq!(entry.next, if i == 6 { 0 } else { i as u16 + 2 });
        }
        assert_eq!(view.index_start, 0x5c);
        assert_eq!(&bytes[0x5c..0x69], b"\x01CompObj\0dir\0");
        assert_eq!(&bytes[0xab..0xb4], &[0; 9]);
        assert_eq!(&bytes[0xfa2..0xfaa], &[1, 0xff, 0xff, 1, 0, 0, 0, 0]);
        let tail = &bytes[0xfaa..];
        assert_eq!(
            (0..6).map(|i| h(tail, i * 2)).collect::<Vec<_>>(),
            [1, 0xfffe, 0x0a03, 0, 0xffff, 0xffff]
        );
        assert_eq!(&tail[12..28], ole_guid(0x204ff));
        assert_eq!(d(tail, 28), 8);
        assert_eq!(&tail[32..40], b"TYPELIB\0");
        assert_eq!(
            (0..6).map(|i| h(tail, 40 + i * 2)).collect::<Vec<_>>(),
            [0xffff, 0xffff, 0x200, 0, 0, 0]
        );
        assert_eq!(d(tail, 52), 0x71b239f4);
        assert_eq!(&tail[56..], &[0; 12]);
    }

    #[test]
    fn library_header_and_all_metadata_fields() {
        let bytes = generate();
        let view = View::parse(&bytes);
        let lib = &bytes[view.library..];
        assert_eq!(
            (h(lib, 0), h(lib, 2), h(lib, 4), h(lib, 6)),
            (0x51cc, 3, 0, 0xffff)
        );
        assert_eq!(view.name(h(lib, 4)), "stdole");
        assert_eq!(h(lib, 8), 14);
        assert_eq!(&lib[10..24], b"OLE Automation");
        assert_eq!(h(lib, 24), 0xffff);
        assert_eq!(d(lib, 26), 0);
        assert_eq!((h(lib, 30), h(lib, 32)), (1, 0x409));
        assert_eq!(d(lib, 34), 0);
        assert_eq!(h(lib, 38), 1);
        assert_eq!((h(lib, 40), h(lib, 42)), (1, 0));
        assert_eq!(&lib[44..60], ole_guid(0x20430));
        assert_eq!(&lib[60..124], &[0xff; 64]);
        assert_eq!(h(lib, 124), 6);
        assert_eq!(d(&bytes, 0x97c), 0x1d8);
        assert_eq!(view.name_header, 0x986);
        let names = [
            "GUID",
            "DISPPARAMS",
            "EXCEPINFO",
            "IUnknown",
            "IDispatch",
            "IEnumVARIANT",
        ];
        let name_offsets = [16, 88, 184, 384, 488, 878];
        let primary = [
            "BAAAAAAAAA",
            "DAAAAAAAAA",
            "FAAAAAAAAA",
            "HAAAAAAAAA",
            "JAAAAAAAAA",
            "LAAAAAAAAA",
        ];
        let alternate = [
            "CAAAAAAAAA",
            "EAAAAAAAAA",
            "GAAAAAAAAA",
            "IAAAAAAAAA",
            "KAAAAAAAAA",
            "MAAAAAAAAA",
        ];
        for (i, meta) in view.metadata.iter().enumerate() {
            assert_eq!(meta.index, primary[i]);
            assert_eq!(meta.alternate, alternate[i]);
            assert_eq!(
                cstr(
                    &bytes,
                    view.index_start + usize::from(view.entries[i].index)
                ),
                meta.index
            );
            assert_eq!(h(meta.rest, 0), 0xffff);
            assert_eq!(h(meta.rest, 2), name_offsets[i]);
            assert_eq!(view.name(h(meta.rest, 2)), names[i]);
            assert_eq!(
                (
                    h(meta.rest, 4),
                    h(meta.rest, 6),
                    d(meta.rest, 8),
                    h(meta.rest, 12)
                ),
                (0, 0xffff, 0, 0xffff)
            );
            let expected_guid = match i {
                0..=2 => vec![0; 16],
                3 => ole_guid(0),
                4 => ole_guid(0x20400),
                5 => ole_guid(0x20404),
                _ => unreachable!(),
            };
            assert_eq!(&meta.rest[14..30], expected_guid);
            assert_eq!(h(meta.rest, 30), if i < 3 { 1 } else { 3 });
        }
    }

    #[test]
    fn all_type_headers_and_every_tail_word() {
        let bytes = generate();
        let view = View::parse(&bytes);
        let tails = [
            [
                0, 4, 0, 0, 0xffff, 0, 0xffff, 0xffff, 104, 0xffff, 0xffff, 0xffff, 0, 0, 0, 0, 16,
                4, 0xffff, 0xffff, 0, 0xffff, 0xffff, 0xffff, 0xffff, 0, 110,
            ],
            [
                0, 4, 0, 0, 0xffff, 0, 0xffff, 0xffff, 20, 0xffff, 0xffff, 0xffff, 0, 0, 0, 0, 28,
                4, 0xffff, 0xffff, 0, 0xffff, 0xffff, 0xffff, 0xffff, 0, 84,
            ],
            [
                0, 9, 0, 0, 0xffff, 0, 0xffff, 0xffff, 0, 0xffff, 0xffff, 0xffff, 0, 0, 0, 0, 24,
                4, 0xffff, 0xffff, 0, 0xffff, 0xffff, 0xffff, 0xffff, 0, 180,
            ],
            [
                3, 0, 0, 0, 0, 0xffff, 0xffff, 88, 0xffff, 0xffff, 0xffff, 0xffff, 0, 0, 0, 0, 4,
                4, 0, 0, 12, 0xffff, 0xffff, 0xffff, 0xffff, 0, 88,
            ],
            [
                4, 0, 1, 0, 22, 0xffff, 0, 192, 0xffff, 0, 0xffff, 0xffff, 0, 0, 0, 0, 4, 4, 0, 0,
                28, 0xffff, 0xffff, 0xffff, 0xffff, 0, 214,
            ],
            [
                4, 0, 1, 0, 22, 0xffff, 0, 126, 0xffff, 0, 0xffff, 0xffff, 0, 0, 0, 0, 4, 4, 0, 0,
                28, 0xffff, 0xffff, 0xffff, 0xffff, 0, 148,
            ],
        ];
        for (i, expected) in tails.iter().enumerate() {
            let ty = view.ty(i);
            let hd = ty.header;
            assert_eq!(h(hd, 0), 0x501);
            assert_eq!(d(hd, 2), if i < 3 { u32::MAX } else { 34 });
            assert_eq!(d(hd, 6), u32::MAX);
            assert_eq!(d(hd, 10), [34, 34, 34, 134, 194, 154][i]);
            assert_eq!(d(hd, 14), u32::MAX);
            assert_eq!(d(hd, 18), 0);
            assert_eq!(d(hd, 22), 0xfffe0000);
            assert_eq!(&hd[26..30], &[2, 0, 2, if i < 3 { 1 } else { 3 }]);
            assert_eq!(d(hd, 30), 0);
            assert_eq!(&ty.tail, expected, "type {i}");
            assert_eq!(ty.group.len(), usize::from(ty.tail[26]));
        }
    }

    #[test]
    fn reference_maps_and_implemented_interface_records() {
        let bytes = generate();
        let view = View::parse(&bytes);
        let expected: [&[usize]; 6] = [&[], &[], &[], &[0], &[3, 0, 1, 2], &[3, 5]];
        for (i, refs) in expected.iter().enumerate() {
            let ty = view.ty(i);
            assert_eq!(&ty.refs, refs);
            if i >= 4 {
                let implementation: Vec<_> = (0..11).map(|j| h(ty.group, j * 2)).collect();
                assert_eq!(
                    implementation,
                    [0x4a, 0xffff, 0xffff, 0x8000, 0x12, 0, 0x4001, 0xfffe, 0xffff, 0x1d, 0]
                );
                assert_eq!(ty.refs[usize::from(h(ty.group, 10))], 3);
            }
        }
    }

    #[test]
    fn all_seventeen_variables_and_nested_descriptions() {
        let expected: [&[(&str, &str)]; 3] = [
            &[
                ("Data1", "ui4"),
                ("Data2", "ui2"),
                ("Data3", "ui2"),
                ("Data4", "[8]ui1"),
            ],
            &[
                ("rgvarg", "*variant"),
                ("rgdispidNamedArgs", "*i4"),
                ("cArgs", "uint"),
                ("cNamedArgs", "uint"),
            ],
            &[
                ("wCode", "ui2"),
                ("wReserved", "ui2"),
                ("bstrSource", "bstr"),
                ("bstrDescription", "bstr"),
                ("bstrHelpFile", "bstr"),
                ("dwHelpContext", "ui4"),
                ("pvReserved", "*void"),
                ("pfnDeferredFillIn", "*void"),
                ("scode", "error"),
            ],
        ];
        let bytes = generate();
        let view = View::parse(&bytes);
        let mut count = 0;
        for (i, fields) in expected.iter().enumerate() {
            let ty = view.ty(i);
            assert_eq!(usize::from(ty.tail[1]), fields.len());
            let mut at = 0;
            for (j, &(name, expected_type)) in fields.iter().enumerate() {
                assert_eq!(ty.group[at], 0x2a);
                let inline = ty.group[at + 1] == 2;
                assert_eq!(
                    ty.group[at + 1],
                    if (i == 0 && j == 3) || (i == 1 && j == 0) {
                        0
                    } else {
                        2
                    }
                );
                assert_eq!(view.name(h(ty.group, at + 4)), name);
                assert_eq!(h(ty.group, at + 6), 0);
                assert_eq!(d(ty.group, at + 10), 0x40000000 + j as u32);
                assert_eq!(
                    (
                        h(ty.group, at + 14),
                        h(ty.group, at + 16),
                        h(ty.group, at + 18)
                    ),
                    (0xfffe, 0xffff, 0)
                );
                let pos = if inline {
                    at + 8
                } else {
                    usize::from(h(ty.group, at + 8))
                };
                let (actual, end) = decode(ty.group, pos, &ty.refs);
                assert_eq!(actual, expected_type);
                let next = if inline { at + 20 } else { end };
                if !inline {
                    assert_eq!(pos, at + 20 + if i == 0 { 24 } else { 0 });
                }
                assert_eq!(
                    h(ty.group, at + 2),
                    if j + 1 == fields.len() {
                        0xffff
                    } else {
                        next as u16
                    }
                );
                at = next;
                count += 1;
            }
            assert_eq!(at, ty.group.len());
        }
        assert_eq!(count, 17);
    }

    #[test]
    fn all_eleven_methods_twenty_four_parameters_and_exact_offsets() {
        let expected = [
            "QueryInterface(riid:in:*user0,ppvObj:out:**void)->hresult",
            "AddRef()->ui4",
            "Release()->ui4",
            "GetTypeInfoCount(pctinfo:out:*uint)->hresult",
            "GetTypeInfo(itinfo:in:uint,lcid:in:ui4,pptinfo:out:**void)->hresult",
            "GetIDsOfNames(riid:in:*user0,rgszNames:in:**i1,cNames:in:uint,lcid:in:ui4,rgdispid:out:*i4)->hresult",
            "Invoke(dispidMember:in:i4,riid:in:*user0,lcid:in:ui4,wFlags:in:ui2,pdispparams:in:*user1,pvarResult:out:*variant,pexcepinfo:out:*user2,puArgErr:out:*uint)->hresult",
            "Next(celt:in:ui4,rgvar:in:*variant,pceltFetched:out:*ui4)->hresult",
            "Skip(celt:in:ui4)->hresult",
            "Reset()->hresult",
            "Clone(ppenum:out:**user5)->hresult",
        ];
        let sizes: [&[usize]; 3] = [&[40, 24, 24], &[28, 40, 52, 72], &[40, 28, 24, 34]];
        let bytes = generate();
        let view = View::parse(&bytes);
        let mut signatures = Vec::new();
        let mut parameter_count = 0;
        for (relative_index, method_sizes) in sizes.iter().enumerate() {
            let i = relative_index + 3;
            let ty = view.ty(i);
            assert_eq!(usize::from(ty.tail[0]), method_sizes.len());
            let mut at = usize::from(ty.tail[4]);
            for (j, &method_size) in method_sizes.iter().enumerate() {
                let name = view.name(h(ty.group, at + 4));
                assert_eq!(&ty.group[at..at + 2], &[0x6c, 0x12]);
                assert_eq!(
                    d(ty.group, at + 6),
                    (if i == 3 { 0x60000000 } else { 0x60010000 }) + j as u32
                );
                assert_eq!(
                    (h(ty.group, at + 10), h(ty.group, at + 12)),
                    (0xfffe, 0xffff)
                );
                assert_eq!(ty.group[at + 16] & 7, 4);
                assert_eq!(ty.group[at + 17], 0x80);
                assert_eq!(
                    h(ty.group, at + 20),
                    4 * (j as u16 + if i == 3 { 0 } else { 3 })
                );
                assert_eq!(h(ty.group, at + 22), u16::from(i != 5));
                let (result, end) = decode(ty.group, at + 18, &ty.refs);
                assert_eq!(end, at + 20);
                let count = usize::from(ty.group[at + 16] >> 3);
                let args = h(ty.group, at + 14);
                assert_eq!(args, if count == 0 { 0xffff } else { at as u16 + 24 });
                let mut indirect = at + 24 + count * 4;
                let mut parameters = Vec::new();
                for k in 0..count {
                    let pair = usize::from(args) + k * 4;
                    let name_bits = h(ty.group, pair);
                    let pos = if name_bits & 1 != 0 {
                        pair + 2
                    } else {
                        let pos = usize::from(h(ty.group, pair + 2));
                        assert_eq!(pos, indirect);
                        pos
                    };
                    let raw = h(ty.group, pos);
                    let direction = match raw & 0xc000 {
                        0 => "in",
                        0x4000 => "out",
                        _ => panic!("unexpected direction"),
                    };
                    let (ty_name, end) = decode(ty.group, pos, &ty.refs);
                    if name_bits & 1 == 0 {
                        indirect = end;
                    } else {
                        assert_eq!(end, pair + 4);
                    }
                    parameters.push(format!(
                        "{}:{direction}:{ty_name}",
                        view.name(name_bits & !1)
                    ));
                    parameter_count += 1;
                }
                assert_eq!(indirect - at, method_size);
                assert_eq!(
                    h(ty.group, at + 2),
                    if j + 1 == usize::from(ty.tail[0]) {
                        0xffff
                    } else {
                        indirect as u16
                    }
                );
                signatures.push(format!("{name}({})->{result}", parameters.join(",")));
                at = indirect;
            }
            assert_eq!(at, ty.group.len());
        }
        assert_eq!(signatures, expected);
        assert_eq!(parameter_count, 24);
    }

    #[test]
    fn name_table_order_hash_duplicates_and_narrow_uninitialized_padding() {
        let bytes = generate();
        let view = View::parse(&bytes);
        assert_eq!(view.names_start, 0xb96);
        assert_eq!(view.names_len, 1036);
        assert_eq!(
            (0..6)
                .map(|i| h(&bytes, view.name_header + i * 2))
                .collect::<Vec<_>>(),
            [0xffff, 1, 2, 0xff00, 0xffff, 0xffff]
        );
        assert!(bytes[view.name_header + 12..view.name_header + 524]
            .iter()
            .all(|&b| b == 0xff));
        let mut names = Vec::new();
        let mut possible_uninitialized = Vec::new();
        let mut padding_count = 0;
        let mut offset = 0;
        while offset < view.names_len {
            let name = view.name(offset as u16);
            names.push(name);
            let end = offset + 8 + name.len() + 1;
            let boundary = (end + 31) & !31;
            let next = if boundary - end < 4 {
                boundary
            } else {
                (end + 1) & !1
            };
            assert!(bytes[view.names_start + end..view.names_start + next]
                .iter()
                .all(|&b| b == 0));
            padding_count += next - end;
            // Upstream explicitly clears the last alignment byte only.
            for byte in end..next.saturating_sub(1) {
                possible_uninitialized.push(view.names_start + byte);
            }
            offset = next;
        }
        assert_eq!(offset, view.names_len);
        assert_eq!(padding_count, 41);
        assert_eq!(
            possible_uninitialized,
            POTENTIALLY_UNINITIALIZED_NAME_PADDING
        );
        assert_eq!(names, "stdole GUID Data1 Data2 Data3 Data4 DISPPARAMS rgvarg rgdispidNamedArgs cArgs cNamedArgs EXCEPINFO wCode wReserved bstrSource bstrDescription bstrHelpFile dwHelpContext pvReserved pfnDeferredFillIn scode IUnknown QueryInterface riid ppvObj AddRef Release IDispatch GetTypeInfoCount pctinfo GetTypeInfo itinfo lcid pptinfo GetIDsOfNames riid rgszNames cNames lcid rgdispid Invoke dispidMember riid lcid wFlags pdispparams pvarResult pexcepinfo puArgErr IEnumVARIANT Next celt rgvar pceltFetched Skip celt Reset Clone ppenum".split_whitespace().collect::<Vec<_>>());
        assert_eq!(names.len(), 59);
    }

    #[test]
    fn name_alignment_boundary_cases_and_no_deduplication() {
        for (length, expected) in [
            (0, 10),
            (19, 28),
            (20, 32),
            (21, 32),
            (22, 32),
            (23, 32),
            (24, 34),
            (50, 60),
            (51, 60),
            (52, 64),
            (54, 64),
            (55, 64),
            (56, 66),
        ] {
            let mut names = Names::default();
            assert_eq!(names.add(&"x".repeat(length)), 0);
            assert_eq!(names.0.len(), expected, "length {length}");
            assert_eq!(&names.0 .0[..8], &[0xff; 8]);
            assert!(names.0 .0[8 + length..].iter().all(|&b| b == 0));
        }
        let mut names = Names::default();
        assert_eq!(names.add("riid"), 0);
        assert_eq!(names.add("riid"), 14);
        assert_eq!(names.add("riid"), 28);
    }

    #[test]
    fn intrinsic_typedef_and_pointer_encodings_preserve_idl_identity() {
        let cases = [
            (Pointer(&Value(Variant)), 0, vec![0x041a, 12], 16),
            (Pointer(&Value(Variant)), 0x4000, vec![0x441a, 12], 16),
            (Pointer(&Value(I4)), 0, vec![0x0e03], 4),
            (Pointer(&Value(Void)), 0, vec![0x0e18], 0),
            (
                Pointer(&Pointer(&Value(Void))),
                0x4000,
                vec![0x441a, 0x0e18],
                0,
            ),
            (Pointer(&Value(Bstr)), 0, vec![0x041a, 8], 4),
            (
                Pointer(&User(TypeId::ExcepInfo)),
                0x4000,
                vec![0x4e1d, 0],
                0,
            ),
        ];
        for (ty, flags, expected, size) in cases {
            let desc = describe(ty, flags, 0, &mut Vec::new());
            let actual: Vec<_> = (0..desc.bytes.len() / 2)
                .map(|i| h(&desc.bytes.0, i * 2))
                .collect();
            assert_eq!(actual, expected);
            assert_eq!(desc.offset, 0);
            assert_eq!(desc.instance_size, size);
        }
        let mut refs = Vec::new();
        assert_eq!(local_href(&mut refs, TypeId::Unknown), 0);
        assert_eq!(local_href(&mut refs, TypeId::ExcepInfo), 4);
        assert_eq!(local_href(&mut refs, TypeId::Unknown), 0);
        assert_eq!(refs, [TypeId::Unknown, TypeId::ExcepInfo]);
    }

    #[test]
    fn deterministic_reentrant_and_thread_independent() {
        let expected = crate::typelib();
        assert_eq!(expected.len(), 4078);
        for _ in 0..8 {
            assert_eq!(crate::typelib(), expected);
        }
        let handles: Vec<_> = (0..4).map(|_| std::thread::spawn(crate::typelib)).collect();
        for handle in handles {
            assert_eq!(handle.join().unwrap(), expected);
        }
    }

    // A small independent test-only IDL declaration reader: it does not compile
    // IDL or influence generation. Checking every token prevents model/source
    // drift, including alias pointer spelling, attributes, and declaration order.
    struct Idl {
        tokens: Vec<String>,
        cursor: usize,
    }
    impl Idl {
        fn new(source: &str) -> Self {
            let mut clean = String::new();
            let mut rest = source;
            while let Some(start) = rest.find("/*") {
                clean.push_str(&rest[..start]);
                clean.push(' ');
                let end = rest[start + 2..].find("*/").unwrap() + start + 4;
                rest = &rest[end..];
            }
            clean.push_str(rest);
            let clean = clean
                .lines()
                .filter(|line| !line.trim_start().starts_with('#'))
                .collect::<Vec<_>>()
                .join("\n");
            let mut chars = clean.chars().peekable();
            let mut tokens = Vec::new();
            while let Some(c) = chars.next() {
                if c.is_whitespace() {
                    continue;
                }
                let mut token = c.to_string();
                if c == '"' {
                    loop {
                        let c = chars.next().unwrap();
                        token.push(c);
                        if c == '"' {
                            break;
                        }
                    }
                } else if c.is_ascii_alphanumeric() || c == '_' {
                    while chars
                        .peek()
                        .is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_')
                    {
                        token.push(chars.next().unwrap());
                    }
                }
                tokens.push(token);
            }
            Self { tokens, cursor: 0 }
        }
        fn peek(&self) -> &str {
            &self.tokens[self.cursor]
        }
        fn take(&mut self) -> String {
            let token = self.tokens[self.cursor].clone();
            self.cursor += 1;
            token
        }
        fn expect(&mut self, expected: &str) {
            assert_eq!(self.take(), expected);
        }
        fn until(&mut self, delimiter: &str) -> Vec<String> {
            let mut tokens = Vec::new();
            while self.peek() != delimiter {
                tokens.push(self.take());
            }
            tokens
        }
        fn attributes(&mut self) -> Vec<String> {
            if self.peek() != "[" {
                return Vec::new();
            }
            self.expect("[");
            let mut attrs = Vec::new();
            let mut current = String::new();
            let mut depth = 0;
            while self.peek() != "]" {
                let token = self.take();
                match token.as_str() {
                    "(" => depth += 1,
                    ")" => depth -= 1,
                    "," if depth == 0 => {
                        attrs.push(std::mem::take(&mut current));
                        continue;
                    }
                    _ => {}
                }
                current.push_str(&token);
            }
            self.expect("]");
            attrs.push(current);
            attrs
        }
    }

    fn idl_scalar(ty: Scalar) -> &'static str {
        match ty {
            I1 => "char",
            Ui1 => "unsignedchar",
            Ui2 => "unsignedshort",
            I4 => "long",
            Ui4 => "unsignedlong",
            Uint => "unsignedint",
            Void => "void",
            Bstr => "BSTR",
            Variant => "VARIANT",
            Scode => "SCODE",
            Hresult => "HRESULT",
        }
    }
    fn idl_type(ty: Type) -> String {
        match ty {
            Value(vt) => idl_scalar(vt).to_owned(),
            Pointer(inner) => format!("{}*", idl_type(*inner)),
            User(id) => id.info().name.to_owned(),
            Array { element, count } => format!("{}[{count}]", idl_scalar(element)),
        }
    }
    fn idl_guid(guid: Guid) -> String {
        let b = guid.data4;
        format!(
            "uuid({:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x})",
            guid.data1, guid.data2, guid.data3, b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]
        )
    }

    #[test]
    fn every_model_declaration_matches_the_pinned_idl() {
        assert_eq!(WINE_COMMIT, "9f8c4ae4d35c7ff4153267aba9618c026f5f5583");
        assert!(IDL_SOURCE.contains("Copyright (C) 2003 Robert Shearman"));
        assert!(IDL_SOURCE.contains("2005 Huw Davies"));
        assert!(IDL_SOURCE.contains("#pragma makedep regtypelib"));
        let mut idl = Idl::new(IDL_SOURCE);
        assert_eq!(
            idl.attributes(),
            [
                "uuid(00020430-0000-0000-C000-000000000046)",
                "restricted",
                "version(1.0)",
                "helpstring(\"OLE Automation\")"
            ]
        );
        idl.expect("library");
        idl.expect(LIBRARY_NAME);
        idl.expect("{");
        for expected in [
            "typedefvoid*VARIANT",
            "typedefwchar_t*BSTR",
            "typedefunsignedlongSCODE",
            "typedefunsignedlongHRESULT",
        ] {
            assert_eq!(idl.until(";").join(""), expected);
            idl.expect(";");
        }
        for info in &TYPES {
            match &info.body {
                Body::Record(fields) => {
                    idl.expect("typedef");
                    idl.expect("struct");
                    idl.expect(info.name);
                    idl.expect("{");
                    for field in *fields {
                        let declaration = idl.until(";");
                        let name_index = declaration
                            .iter()
                            .position(|token| token == field.name)
                            .unwrap();
                        let ty = declaration[..name_index].join("")
                            + &declaration[name_index + 1..].join("");
                        assert_eq!(ty, idl_type(field.ty), "{}.{}", info.name, field.name);
                        idl.expect(";");
                    }
                    idl.expect("}");
                    idl.expect(info.name);
                    idl.expect(";");
                }
                Body::Interface { parent, methods } => {
                    let attrs = idl.attributes();
                    assert_eq!(
                        attrs
                            .iter()
                            .map(|s| s.to_ascii_lowercase())
                            .collect::<Vec<_>>(),
                        ["odl".to_owned(), idl_guid(info.guid)]
                    );
                    idl.expect("interface");
                    idl.expect(info.name);
                    if let Some(parent) = parent {
                        idl.expect(":");
                        idl.expect(parent.info().name);
                    }
                    idl.expect("{");
                    for method in *methods {
                        assert_eq!(
                            idl.attributes(),
                            if method.restricted {
                                vec!["restricted"]
                            } else {
                                vec![]
                            }
                        );
                        let mut declaration = idl.until("(");
                        assert_eq!(declaration.pop().unwrap(), method.name);
                        assert_eq!(declaration.join(""), idl_scalar(method.result));
                        idl.expect("(");
                        for (i, parameter) in method.parameters.iter().enumerate() {
                            if i != 0 {
                                idl.expect(",");
                            }
                            assert_eq!(
                                idl.attributes(),
                                [match parameter.direction {
                                    Direction::In => "in",
                                    Direction::Out => "out",
                                }]
                            );
                            let delimiter = if i + 1 == method.parameters.len() {
                                ")"
                            } else {
                                ","
                            };
                            let mut declaration = idl.until(delimiter);
                            assert_eq!(declaration.pop().unwrap(), parameter.name);
                            assert_eq!(declaration.join(""), idl_type(parameter.ty));
                        }
                        idl.expect(")");
                        idl.expect(";");
                    }
                    idl.expect("}");
                }
            }
        }
        idl.expect("}");
        idl.expect(";");
        assert_eq!(idl.cursor, idl.tokens.len());
    }
}
