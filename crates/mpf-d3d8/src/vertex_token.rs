//! Decoder for D3D8 vertex-shader declaration tokens.
//!
//! The token fields and operand lengths follow Wine's `dlls/d3d8/vertexdeclaration.c`
//! `parse_token()` implementation and `include/d3d8types.h` definitions.

use std::fmt;

const TOKEN_TYPE_SHIFT: u32 = 29;
const TOKEN_TYPE_MASK: u32 = 0x7 << TOKEN_TYPE_SHIFT;
const TOKEN_FLAG_SHIFT: u32 = 28;
const TOKEN_FLAG_MASK: u32 = 1 << TOKEN_FLAG_SHIFT;
const DATA_TYPE_SHIFT: u32 = 16;
const DATA_TYPE_MASK: u32 = 0xf << DATA_TYPE_SHIFT;
const REGISTER_MASK: u32 = 0x1f;
const COUNT_SHIFT: u32 = 25;
const COUNT_MASK: u32 = 0xf << COUNT_SHIFT;
const TESS_INPUT_SHIFT: u32 = 20;
const TESS_INPUT_MASK: u32 = 0xf << TESS_INPUT_SHIFT;
const EXT_INFO_MASK: u32 = 0x00ff_ffff;

/// D3D8 vertex declaration data formats, in their D3DVSDT numeric order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DataType {
    Float1,
    Float2,
    Float3,
    Float4,
    D3dColor,
    UByte4,
    Short2,
    Short4,
}

impl TryFrom<u32> for DataType {
    type Error = VertexTokenError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Float1),
            1 => Ok(Self::Float2),
            2 => Ok(Self::Float3),
            3 => Ok(Self::Float4),
            4 => Ok(Self::D3dColor),
            5 => Ok(Self::UByte4),
            6 => Ok(Self::Short2),
            7 => Ok(Self::Short4),
            other => Err(VertexTokenError::UnknownDataType(other)),
        }
    }
}

/// A decoded D3D8 vertex-shader declaration token.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VertexToken {
    Nop,
    End,
    Stream {
        number: u32,
    },
    StreamTess,
    Skip {
        count: u32,
    },
    Reg {
        register: u32,
        data_type: DataType,
    },
    TessUv {
        register: u32,
        data_type: DataType,
    },
    TessNormal {
        input: u32,
        output: u32,
        data_type: DataType,
    },
    ConstMem {
        count: u32,
    },
    Ext {
        count: u32,
        info: u32,
    },
}

/// An invalid or unsupported field encountered while decoding a token.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VertexTokenError {
    UnknownTokenType(u32),
    UnknownDataType(u32),
    UnknownRegister(u32),
}

impl fmt::Display for VertexTokenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownTokenType(token_type) => {
                write!(f, "unknown vertex declaration token type {token_type}")
            }
            Self::UnknownDataType(data_type) => {
                write!(f, "unknown vertex data type {data_type}")
            }
            Self::UnknownRegister(register) => write!(f, "unknown vertex register {register}"),
        }
    }
}

impl std::error::Error for VertexTokenError {}

fn decode_register(value: u32) -> Result<u32, VertexTokenError> {
    if value <= 16 {
        Ok(value)
    } else {
        Err(VertexTokenError::UnknownRegister(value))
    }
}

fn decode_data_type(token: u32) -> Result<DataType, VertexTokenError> {
    DataType::try_from((token & DATA_TYPE_MASK) >> DATA_TYPE_SHIFT)
}

/// Decode one D3D8 vertex declaration token.
///
/// This decodes the token DWORD only; operand DWORDs following constant-memory and extension
/// tokens are not read.
pub fn decode_token(token: u32) -> Result<VertexToken, VertexTokenError> {
    let token_type = (token & TOKEN_TYPE_MASK) >> TOKEN_TYPE_SHIFT;
    match token_type {
        0 => Ok(VertexToken::Nop),
        1 if token & TOKEN_FLAG_MASK != 0 => Ok(VertexToken::StreamTess),
        1 => Ok(VertexToken::Stream {
            number: token & 0xf,
        }),
        2 if token & TOKEN_FLAG_MASK != 0 => Ok(VertexToken::Skip {
            count: (token & DATA_TYPE_MASK) >> DATA_TYPE_SHIFT,
        }),
        2 => Ok(VertexToken::Reg {
            register: decode_register(token & REGISTER_MASK)?,
            data_type: decode_data_type(token)?,
        }),
        3 if token & TOKEN_FLAG_MASK != 0 => Ok(VertexToken::TessUv {
            register: decode_register(token & REGISTER_MASK)?,
            data_type: decode_data_type(token)?,
        }),
        3 => Ok(VertexToken::TessNormal {
            input: decode_register((token & TESS_INPUT_MASK) >> TESS_INPUT_SHIFT)?,
            output: decode_register(token & REGISTER_MASK)?,
            data_type: decode_data_type(token)?,
        }),
        4 => Ok(VertexToken::ConstMem {
            count: (token & COUNT_MASK) >> COUNT_SHIFT,
        }),
        5 => Ok(VertexToken::Ext {
            count: (token & COUNT_MASK) >> COUNT_SHIFT,
            info: token & EXT_INFO_MASK,
        }),
        7 => Ok(VertexToken::End),
        other => Err(VertexTokenError::UnknownTokenType(other)),
    }
}

/// Return the number of DWORDs occupied by this token and its operands.
///
/// As in Wine's `parse_token()`, unknown token types have length one.
pub fn token_len(token: u32) -> usize {
    match (token & TOKEN_TYPE_MASK) >> TOKEN_TYPE_SHIFT {
        4 => 4 * ((token & COUNT_MASK) >> COUNT_SHIFT) as usize + 1,
        5 => ((token & COUNT_MASK) >> COUNT_SHIFT) as usize + 1,
        _ => 1,
    }
}
