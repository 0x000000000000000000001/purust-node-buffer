// Immutable buffers (and the mutable `Node.Buffer` alias) share one native
// representation: a reference-counted byte vector plus a view range. Slices
// share the vector, so mutating a mutable slice updates the original, exactly
// like Node's overlapping `Buffer.slice`.
use std::rc::Rc;
use std::sync::Mutex;

use Purs_Node_Encoding::{
    purust_encoding_decode, purust_encoding_encode, purust_encoding_from_adt,
    purust_encoding_from_name,
};

pub struct ImmutableBuffer {
    data: Rc<Mutex<Vec<u8>>>,
    offset: usize,
    length: usize,
}

impl ImmutableBuffer {
    pub fn len(&self) -> usize {
        self.length
    }

    pub fn bytes(&self) -> Vec<u8> {
        self.data.lock().unwrap()[self.offset..self.offset + self.length].to_vec()
    }

    /// Runs `f` on the view's bytes; mutations affect every handle that shares
    /// the underlying storage.
    pub fn with_bytes_mut<T>(&self, f: impl FnOnce(&mut [u8]) -> T) -> T {
        let mut data = self.data.lock().unwrap();
        f(&mut data[self.offset..self.offset + self.length])
    }

    pub fn view(&self, start: usize, end: usize) -> Rc<ImmutableBuffer> {
        Rc::new(ImmutableBuffer {
            data: self.data.clone(),
            offset: self.offset + start,
            length: end.saturating_sub(start),
        })
    }
}

pub fn purust_buffer_from_bytes(bytes: Vec<u8>) -> Rc<ImmutableBuffer> {
    let length = bytes.len();
    Rc::new(ImmutableBuffer {
        data: Rc::new(Mutex::new(bytes)),
        offset: 0,
        length,
    })
}

pub fn purust_buffer_box(buffer: Rc<ImmutableBuffer>) -> crate::UnknownType {
    crate::Value::Class(Rc::new(buffer))
}

pub fn purust_buffer_unbox(value: &crate::UnknownType) -> Rc<ImmutableBuffer> {
    value.unwrap_class::<Rc<ImmutableBuffer>>().clone()
}

/// Node clamps slice bounds and resolves negative indices from the end.
pub fn purust_buffer_slice(
    buffer: &Rc<ImmutableBuffer>,
    start: i64,
    end: i64,
) -> Rc<ImmutableBuffer> {
    let length = buffer.len() as i64;
    let resolve = |index: i64| -> i64 {
        let index = if index < 0 { length + index } else { index };
        index.clamp(0, length)
    };
    let start = resolve(start);
    let end = resolve(end);
    if end <= start {
        buffer.view(0, 0)
    } else {
        buffer.view(start as usize, end as usize)
    }
}

fn compare_bytes(left: &[u8], right: &[u8]) -> i64 {
    for (a, b) in left.iter().zip(right.iter()) {
        if a != b {
            return if a < b { -1 } else { 1 };
        }
    }
    (left.len() as i64 - right.len() as i64).signum()
}

pub fn purust_buffer_read_number(kind: &str, bytes: &[u8], offset: usize) -> f64 {
    let required = match kind {
        "UInt8" | "Int8" => 1,
        "UInt16LE" | "UInt16BE" | "Int16LE" | "Int16BE" => 2,
        "UInt32LE" | "UInt32BE" | "Int32LE" | "Int32BE" | "FloatLE" | "FloatBE" => 4,
        "DoubleLE" | "DoubleBE" => 8,
        other => panic!("Unsupported buffer read type: {}", other),
    };
    if offset + required > bytes.len() {
        panic!("Attempt to access memory outside buffer bounds");
    }
    let slice = &bytes[offset..offset + required];
    match kind {
        "UInt8" => slice[0] as f64,
        "Int8" => (slice[0] as i8) as f64,
        "UInt16LE" => u16::from_le_bytes([slice[0], slice[1]]) as f64,
        "UInt16BE" => u16::from_be_bytes([slice[0], slice[1]]) as f64,
        "Int16LE" => i16::from_le_bytes([slice[0], slice[1]]) as f64,
        "Int16BE" => i16::from_be_bytes([slice[0], slice[1]]) as f64,
        "UInt32LE" => u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]) as f64,
        "UInt32BE" => u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]) as f64,
        "Int32LE" => i32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]) as f64,
        "Int32BE" => i32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]) as f64,
        "FloatLE" => f32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]) as f64,
        "FloatBE" => f32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]) as f64,
        "DoubleLE" => f64::from_le_bytes([slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7]]),
        "DoubleBE" => f64::from_be_bytes([slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7]]),
        other => panic!("Unsupported buffer read type: {}", other),
    }
}

pub fn purust_buffer_write_number(kind: &str, bytes: &mut [u8], offset: usize, value: f64) {
    let required = match kind {
        "UInt8" | "Int8" => 1,
        "UInt16LE" | "UInt16BE" | "Int16LE" | "Int16BE" => 2,
        "UInt32LE" | "UInt32BE" | "Int32LE" | "Int32BE" | "FloatLE" | "FloatBE" => 4,
        "DoubleLE" | "DoubleBE" => 8,
        other => panic!("Unsupported buffer write type: {}", other),
    };
    if offset + required > bytes.len() {
        panic!("Attempt to access memory outside buffer bounds");
    }
    // Node converts through ToInteger/ToUintN with 32-bit wrapping semantics.
    let integer = if value.is_nan() { 0.0 } else { value.trunc() };
    let as_i64 = |bits: u32| -> i64 {
        let modulo = integer.rem_euclid(2f64.powi(bits as i32));
        let signed = if modulo >= 2f64.powi(bits as i32 - 1) {
            modulo - 2f64.powi(bits as i32)
        } else {
            modulo
        };
        signed as i64
    };
    let target = &mut bytes[offset..offset + required];
    match kind {
        "UInt8" => target.copy_from_slice(&[as_i64(8) as u8]),
        "Int8" => target.copy_from_slice(&[(as_i64(8) as i8) as u8]),
        "UInt16LE" => target.copy_from_slice(&(as_i64(16) as u16).to_le_bytes()),
        "UInt16BE" => target.copy_from_slice(&(as_i64(16) as u16).to_be_bytes()),
        "Int16LE" => target.copy_from_slice(&(as_i64(16) as i16).to_le_bytes()),
        "Int16BE" => target.copy_from_slice(&(as_i64(16) as i16).to_be_bytes()),
        "UInt32LE" => target.copy_from_slice(&(as_i64(32) as u32).to_le_bytes()),
        "UInt32BE" => target.copy_from_slice(&(as_i64(32) as u32).to_be_bytes()),
        "Int32LE" => target.copy_from_slice(&(as_i64(32) as i32).to_le_bytes()),
        "Int32BE" => target.copy_from_slice(&(as_i64(32) as i32).to_be_bytes()),
        "FloatLE" => target.copy_from_slice(&(value as f32).to_le_bytes()),
        "FloatBE" => target.copy_from_slice(&(value as f32).to_be_bytes()),
        "DoubleLE" => target.copy_from_slice(&value.to_le_bytes()),
        "DoubleBE" => target.copy_from_slice(&value.to_be_bytes()),
        other => panic!("Unsupported buffer write type: {}", other),
    }
}

pub fn Node_Buffer_Immutable_alloc(size: i64) -> Rc<ImmutableBuffer> {
    purust_buffer_from_bytes(vec![0; size.max(0) as usize])
}

pub fn Node_Buffer_Immutable_fromArray(values: crate::UnknownType) -> Rc<ImmutableBuffer> {
    let bytes = if let Some(b) = values.byte_array_slice_now() {
        b.to_vec()
    } else if let Some(ints) = values.int32_array_slice_now() {
        ints.iter().map(|&value| value as u8).collect()
    } else if let Some(ints) = values.int_array_slice_now() {
        ints.iter().map(|&value| value as u8).collect()
    } else {
        values
            .unwrap_array()
            .iter()
            .map(|value| value.unwrap_int() as u8)
            .collect()
    };
    purust_buffer_from_bytes(bytes)
}

pub fn Node_Buffer_Immutable_fromArrayBuffer(
    buffer: Rc<Purs_Data_ArrayBuffer_Types::ArrayBuffer>,
) -> Rc<ImmutableBuffer> {
    purust_buffer_from_bytes(buffer.0.clone())
}

pub fn Node_Buffer_Immutable_toArrayBuffer(
    buffer: Rc<ImmutableBuffer>,
) -> Rc<Purs_Data_ArrayBuffer_Types::ArrayBuffer> {
    Rc::new(Purs_Data_ArrayBuffer_Types::ArrayBuffer(buffer.bytes()))
}

pub fn Node_Buffer_Immutable_toArray(buffer: Rc<ImmutableBuffer>) -> crate::UnknownType {
    let data = buffer.data.lock().unwrap();
    let bytes = &data[buffer.offset..buffer.offset + buffer.length];
    purust_core::mk_byte_array(bytes.to_vec())
}

pub fn Node_Buffer_Immutable_size(buffer: Rc<ImmutableBuffer>) -> i64 {
    buffer.len() as i64
}

pub fn Node_Buffer_Immutable_showImpl(buffer: Rc<ImmutableBuffer>) -> String {
    let bytes = buffer.bytes();
    let mut text = String::from("<Buffer");
    for byte in bytes.iter().take(50) {
        text.push_str(&format!(" {:02x}", byte));
    }
    if bytes.len() > 50 {
        text.push_str(&format!(" ... {} more bytes", bytes.len() - 50));
    }
    text.push('>');
    text
}

pub fn Node_Buffer_Immutable_concat(buffers: crate::UnknownType) -> Rc<ImmutableBuffer> {
    let mut bytes = Vec::new();
    for value in buffers.unwrap_array().iter() {
        let buffer = purust_buffer_unbox(value);
        bytes.extend_from_slice(&buffer.bytes());
    }
    purust_buffer_from_bytes(bytes)
}

pub fn Node_Buffer_Immutable_eqImpl() -> crate::UnknownType {
    crate::Value::Func2(purust_core::Func2::Shared(Rc::new(|left, right| {
        let left = purust_buffer_unbox(&left);
        let right = purust_buffer_unbox(&right);
        crate::mk_bool(left.bytes() == right.bytes())
    })))
}

pub fn Node_Buffer_Immutable_compareImpl() -> crate::UnknownType {
    crate::Value::Func2(purust_core::Func2::Shared(Rc::new(|left, right| {
        let left = purust_buffer_unbox(&left);
        let right = purust_buffer_unbox(&right);
        crate::mk_int(compare_bytes(&left.bytes(), &right.bytes()))
    })))
}

pub fn Node_Buffer_Immutable_fromStringImpl() -> crate::UnknownType {
    crate::Value::Func2(purust_core::Func2::Shared(Rc::new(|value, encoding| {
        let value = value.unwrap_string();
        let encoding = purust_encoding_from_name(&encoding.unwrap_string());
        purust_buffer_box(purust_buffer_from_bytes(purust_encoding_encode(
            encoding, &value,
        )))
    })))
}

pub fn Node_Buffer_Immutable_toStringImpl() -> crate::UnknownType {
    crate::Value::Func2(purust_core::Func2::Shared(Rc::new(|encoding, buffer| {
        let encoding = purust_encoding_from_name(&encoding.unwrap_string());
        let buffer = purust_buffer_unbox(&buffer);
        crate::Value::String(purust_encoding_decode(encoding, &buffer.bytes()))
    })))
}

pub fn Node_Buffer_Immutable_toStringSubImpl() -> crate::UnknownType {
    crate::Value::Func4(purust_core::Func4::Shared(Rc::new(
        |encoding, start, end, buffer| {
            let encoding = purust_encoding_from_adt(&encoding.unwrap_class::<crate::Encoding>().clone());
            let buffer = purust_buffer_unbox(&buffer);
            let sliced = purust_buffer_slice(&buffer, start.unwrap_int(), end.unwrap_int());
            crate::Value::String(purust_encoding_decode(encoding, &sliced.bytes()))
        },
    )))
}

pub fn Node_Buffer_Immutable_readStringImpl() -> crate::UnknownType {
    crate::Value::Func4(purust_core::Func4::Shared(Rc::new(
        |encoding, start, end, buffer| {
            let encoding = purust_encoding_from_name(&encoding.unwrap_string());
            let buffer = purust_buffer_unbox(&buffer);
            let sliced = purust_buffer_slice(&buffer, start.unwrap_int(), end.unwrap_int());
            crate::Value::String(purust_encoding_decode(encoding, &sliced.bytes()))
        },
    )))
}

pub fn Node_Buffer_Immutable_readImpl() -> crate::UnknownType {
    crate::Value::Func3(purust_core::Func3::Shared(Rc::new(
        |kind, offset, buffer| {
            let kind = kind.unwrap_string();
            let offset = offset.unwrap_int().max(0) as usize;
            let buffer = purust_buffer_unbox(&buffer);
            crate::mk_number(purust_buffer_read_number(&kind, &buffer.bytes(), offset))
        },
    )))
}

pub fn Node_Buffer_Immutable_getAtOffsetImpl() -> crate::UnknownType {
    crate::Value::Func2(purust_core::Func2::Shared(Rc::new(|offset, buffer| {
        let offset = offset.unwrap_int();
        let buffer = purust_buffer_unbox(&buffer);
        let nullable = if offset < 0 || offset as usize >= buffer.len() {
            Purs_Data_Nullable::Data_Nullable_null()
        } else {
            let byte = {
                let data = buffer.data.lock().unwrap();
                data[buffer.offset + offset as usize]
            };
            Purs_Data_Nullable::Data_Nullable_notNull(crate::mk_int(byte as i64))
        };
        crate::Value::Class(Rc::new(nullable))
    })))
}

pub fn Node_Buffer_Immutable_concatToLength() -> crate::UnknownType {
    crate::Value::Func2(purust_core::Func2::Shared(Rc::new(|buffers, length| {
        let mut bytes = Vec::new();
        for value in buffers.unwrap_array().iter() {
            let buffer = purust_buffer_unbox(value);
            bytes.extend_from_slice(&buffer.bytes());
        }
        let length = length.unwrap_int().max(0) as usize;
        bytes.resize(length, 0);
        purust_buffer_box(purust_buffer_from_bytes(bytes))
    })))
}

pub fn Node_Buffer_Immutable_sliceImpl() -> crate::UnknownType {
    crate::Value::Func3(purust_core::Func3::Shared(Rc::new(
        |start, end, buffer| {
            let buffer = purust_buffer_unbox(&buffer);
            purust_buffer_box(purust_buffer_slice(
                &buffer,
                start.unwrap_int(),
                end.unwrap_int(),
            ))
        },
    )))
}

pub fn Node_Buffer_Immutable_comparePartsImpl() -> crate::UnknownType {
    crate::Value::Func6(purust_core::Func6::Shared(Rc::new(
        |source, target, target_start, target_end, source_start, source_end| {
            let source = purust_buffer_unbox(&source);
            let target = purust_buffer_unbox(&target);
            let source = purust_buffer_slice(
                &source,
                source_start.unwrap_int(),
                source_end.unwrap_int(),
            );
            let target = purust_buffer_slice(
                &target,
                target_start.unwrap_int(),
                target_end.unwrap_int(),
            );
            let ordering = compare_bytes(&source.bytes(), &target.bytes());
            crate::mk_int(ordering)
        },
    )))
}
