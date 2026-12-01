use mpf_d3d8::{decode_token, token_len, DataType, VertexToken, VertexTokenError};

const END: u32 = 7 << 29;
const BIT28: u32 = 1 << 28;

fn streamdata(data_type: u32, register: u32) -> u32 {
    (2 << 29) | (data_type << 16) | register
}

#[test]
fn nop_and_end_tokens_decode_without_operands() {
    assert_eq!(decode_token(0), Ok(VertexToken::Nop));
    assert_eq!(decode_token(END), Ok(VertexToken::End));
    assert_eq!(token_len(0), 1);
    assert_eq!(token_len(END), 1);
}

#[test]
fn stream_token_reports_stream_number() {
    assert_eq!(
        decode_token((1 << 29) | 3),
        Ok(VertexToken::Stream { number: 3 })
    );
}

#[test]
fn tessellated_stream_token_ignores_number() {
    assert_eq!(
        decode_token((1 << 29) | BIT28 | 3),
        Ok(VertexToken::StreamTess)
    );
}

#[test]
fn skip_token_reports_skip_count() {
    assert_eq!(
        decode_token((2 << 29) | BIT28 | (5 << 16)),
        Ok(VertexToken::Skip { count: 5 })
    );
}

#[test]
fn register_token_reports_register_and_data_type() {
    assert_eq!(
        decode_token(streamdata(2, 7)),
        Ok(VertexToken::Reg {
            register: 7,
            data_type: DataType::Float3,
        })
    );
}

#[test]
fn register_token_accepts_highest_register() {
    assert_eq!(
        decode_token(streamdata(0, 16)),
        Ok(VertexToken::Reg {
            register: 16,
            data_type: DataType::Float1,
        })
    );
}

#[test]
fn every_data_type_decodes() {
    let expected = [
        DataType::Float1,
        DataType::Float2,
        DataType::Float3,
        DataType::Float4,
        DataType::D3dColor,
        DataType::UByte4,
        DataType::Short2,
        DataType::Short4,
    ];
    for (bits, data_type) in expected.into_iter().enumerate() {
        assert_eq!(
            decode_token(streamdata(bits as u32, 0)),
            Ok(VertexToken::Reg {
                register: 0,
                data_type,
            })
        );
    }
}

#[test]
fn tessellator_uv_token_reports_register_and_data_type() {
    assert_eq!(
        decode_token((3 << 29) | BIT28 | (1 << 16) | 9),
        Ok(VertexToken::TessUv {
            register: 9,
            data_type: DataType::Float2,
        })
    );
}

#[test]
fn tessellator_normal_token_reports_input_output_and_data_type() {
    assert_eq!(
        decode_token((3 << 29) | (3 << 20) | (3 << 16) | 7),
        Ok(VertexToken::TessNormal {
            input: 3,
            output: 7,
            data_type: DataType::Float4,
        })
    );
}

#[test]
fn constant_memory_token_length_covers_four_dwords_per_constant() {
    let token = (4 << 29) | (2 << 25);
    assert_eq!(decode_token(token), Ok(VertexToken::ConstMem { count: 2 }));
    assert_eq!(token_len(token), 9);
}

#[test]
fn extension_token_length_covers_its_count() {
    let token = (5 << 29) | (3 << 25) | 0x1234;
    assert_eq!(
        decode_token(token),
        Ok(VertexToken::Ext {
            count: 3,
            info: 0x1234,
        })
    );
    assert_eq!(token_len(token), 4);
}

#[test]
fn unknown_token_type_is_an_error_with_length_one() {
    let token = 6 << 29;
    assert_eq!(
        decode_token(token),
        Err(VertexTokenError::UnknownTokenType(6))
    );
    assert_eq!(token_len(token), 1);
}

#[test]
fn out_of_range_register_is_an_error() {
    assert_eq!(
        decode_token(streamdata(0, 17)),
        Err(VertexTokenError::UnknownRegister(17))
    );
}

#[test]
fn out_of_range_data_type_is_an_error() {
    assert_eq!(
        decode_token(streamdata(8, 0)),
        Err(VertexTokenError::UnknownDataType(8))
    );
}

#[test]
fn operand_lengths_match_the_full_count_field_range() {
    let max_const = (4 << 29) | (15 << 25);
    let max_ext = (5 << 29) | (15 << 25);

    assert_eq!(token_len(max_const), 61);
    assert_eq!(token_len(max_ext), 16);
    assert_eq!(
        decode_token(max_const),
        Ok(VertexToken::ConstMem { count: 15 })
    );
    assert_eq!(
        decode_token(max_ext),
        Ok(VertexToken::Ext { count: 15, info: 0 })
    );
}

#[test]
fn token_fields_are_limited_to_their_declared_masks() {
    assert_eq!(
        decode_token((1 << 29) | 0x10),
        Ok(VertexToken::Stream { number: 0 })
    );
    assert_eq!(
        decode_token((3 << 29) | (2 << 20) | (2 << 16) | 1),
        Ok(VertexToken::TessNormal {
            input: 2,
            output: 1,
            data_type: DataType::Float3,
        })
    );
}

#[test]
fn tessellator_registers_are_validated() {
    assert_eq!(
        decode_token((3 << 29) | (1 << 16) | 17),
        Err(VertexTokenError::UnknownRegister(17))
    );
}

#[test]
fn errors_render_their_offending_value() {
    assert_eq!(
        VertexTokenError::UnknownRegister(17).to_string(),
        "unknown vertex register 17"
    );
    assert_eq!(
        VertexTokenError::UnknownDataType(8).to_string(),
        "unknown vertex data type 8"
    );
    assert_eq!(
        VertexTokenError::UnknownTokenType(6).to_string(),
        "unknown vertex declaration token type 6"
    );
}
