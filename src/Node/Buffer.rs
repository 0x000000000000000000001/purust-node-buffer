// unsafeFreeze/unsafeThaw/slice preserve the underlying Node buffer identity.
// ImmutableBuffer's native declaration owns the shared representation.
pub type Buffer = Purs_Node_Buffer_Immutable::ImmutableBuffer;

// Mutable `Node.Buffer` operations. The mutable buffer aliases the immutable
// representation (`pub type Buffer = ImmutableBuffer`), so these functions
// mutate the shared byte vector through its view. Like the JavaScript FFI and
// the other purust ports, the `EffectFnN` implementations return the result
// value; `runEffectFnN` supplies the surrounding `Effect`.
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering};

use Purs_Node_Buffer_Immutable::{
    purust_buffer_box, purust_buffer_from_bytes, purust_buffer_slice, purust_buffer_unbox,
    purust_buffer_write_number,
};
use Purs_Node_Encoding::{
    purust_encoding_decode, purust_encoding_encode, purust_encoding_from_name,
};

static POOL_SIZE: AtomicI64 = AtomicI64::new(8192);

fn boxed_copy(buffer: &Rc<Purs_Node_Buffer_Immutable::ImmutableBuffer>) -> crate::UnknownType {
    purust_buffer_box(purust_buffer_from_bytes(buffer.bytes()))
}

pub fn Node_Buffer_allocUnsafeImpl() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Shared(Rc::new(|size| {
        // `allocUnsafe` leaves the memory uninitialized in Node; zeroes are an
        // equally valid content for uninitialized memory and keep replays
        // deterministic.
        purust_buffer_box(purust_buffer_from_bytes(vec![
            0;
            size.unwrap_int().max(0) as usize
        ]))
    })))
}

pub fn Node_Buffer_allocUnsafeSlowImpl() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Shared(Rc::new(|size| {
        purust_buffer_box(purust_buffer_from_bytes(vec![
            0;
            size.unwrap_int().max(0) as usize
        ]))
    })))
}

pub fn Node_Buffer_freezeImpl() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Shared(Rc::new(|buffer| {
        boxed_copy(&purust_buffer_unbox(&buffer))
    })))
}

pub fn Node_Buffer_thawImpl() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Shared(Rc::new(|buffer| {
        boxed_copy(&purust_buffer_unbox(&buffer))
    })))
}

pub fn Node_Buffer_writeInternal() -> crate::UnknownType {
    crate::Value::Func4(purust_core::Func4::Shared(Rc::new(
        |kind, value, offset, buffer| {
            let kind = kind.unwrap_string();
            let offset = offset.unwrap_int().max(0) as usize;
            let number = value.unwrap_number();
            let buffer = purust_buffer_unbox(&buffer);
            buffer.with_bytes_mut(|bytes| {
                purust_buffer_write_number(&kind, bytes, offset, number)
            });
            crate::Value::Unit
        },
    )))
}

pub fn Node_Buffer_writeStringInternal() -> crate::UnknownType {
    crate::Value::Func5(purust_core::Func5::Shared(Rc::new(
        |encoding, offset, length, value, buffer| {
            let encoding = purust_encoding_from_name(&encoding.unwrap_string());
            let encoded = purust_encoding_encode(encoding, &value.unwrap_string());
            let offset = offset.unwrap_int().max(0) as usize;
            let length = length.unwrap_int().max(0) as usize;
            let buffer = purust_buffer_unbox(&buffer);
            let written = buffer.with_bytes_mut(|bytes| {
                if offset >= bytes.len() {
                    return 0;
                }
                let available = bytes.len() - offset;
                let count = encoded.len().min(length).min(available);
                bytes[offset..offset + count].copy_from_slice(&encoded[..count]);
                count
            });
            crate::mk_int(written as i64)
        },
    )))
}

pub fn Node_Buffer_setAtOffsetImpl() -> crate::UnknownType {
    crate::Value::Func3(purust_core::Func3::Shared(Rc::new(|octet, offset, buffer| {
        let offset = offset.unwrap_int();
        if offset >= 0 {
            let buffer = purust_buffer_unbox(&buffer);
            buffer.with_bytes_mut(|bytes| {
                if (offset as usize) < bytes.len() {
                    bytes[offset as usize] = octet.unwrap_int() as u8;
                }
            });
        }
        crate::Value::Unit
    })))
}

pub fn Node_Buffer_copyImpl() -> crate::UnknownType {
    crate::Value::Func5(purust_core::Func5::Shared(Rc::new(
        |source_start, source_end, source, target_start, target| {
            let source = purust_buffer_unbox(&source);
            let target = purust_buffer_unbox(&target);
            let source = purust_buffer_slice(
                &source,
                source_start.unwrap_int(),
                source_end.unwrap_int(),
            );
            let source = source.bytes();
            let target_start = target_start.unwrap_int().max(0) as usize;
            let copied = target.with_bytes_mut(|bytes| {
                if target_start >= bytes.len() {
                    return 0;
                }
                let count = source.len().min(bytes.len() - target_start);
                bytes[target_start..target_start + count].copy_from_slice(&source[..count]);
                count
            });
            crate::mk_int(copied as i64)
        },
    )))
}

pub fn Node_Buffer_fillImpl() -> crate::UnknownType {
    crate::Value::Func4(purust_core::Func4::Shared(Rc::new(
        |octet, start, end, buffer| {
            let buffer = purust_buffer_unbox(&buffer);
            let view = purust_buffer_slice(&buffer, start.unwrap_int(), end.unwrap_int());
            view.with_bytes_mut(|bytes| bytes.fill(octet.unwrap_int() as u8));
            crate::Value::Unit
        },
    )))
}

pub fn Node_Buffer_poolSize() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Static(|_| {
        crate::mk_int(POOL_SIZE.load(Ordering::Relaxed))
    }))
}

pub fn Node_Buffer_setPoolSizeImpl() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Shared(Rc::new(|size| {
        POOL_SIZE.store(size.unwrap_int(), Ordering::Relaxed);
        crate::Value::Unit
    })))
}

fn swap(buffer: &Rc<Purs_Node_Buffer_Immutable::ImmutableBuffer>, width: usize) {
    buffer.with_bytes_mut(|bytes| {
        if bytes.len() % width != 0 {
            panic!("Buffer size must be a multiple of {}", width * 8);
        }
        for chunk in bytes.chunks_exact_mut(width) {
            chunk.reverse();
        }
    });
}

pub fn Node_Buffer_swap16Impl() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Shared(Rc::new(|buffer| {
        let buffer = purust_buffer_unbox(&buffer);
        swap(&buffer, 2);
        purust_buffer_box(buffer.clone())
    })))
}

pub fn Node_Buffer_swap32Impl() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Shared(Rc::new(|buffer| {
        let buffer = purust_buffer_unbox(&buffer);
        swap(&buffer, 4);
        purust_buffer_box(buffer.clone())
    })))
}

pub fn Node_Buffer_swap64Impl() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Shared(Rc::new(|buffer| {
        let buffer = purust_buffer_unbox(&buffer);
        swap(&buffer, 8);
        purust_buffer_box(buffer.clone())
    })))
}

pub fn Node_Buffer_transcodeImpl() -> crate::UnknownType {
    crate::Value::Func3(purust_core::Func3::Shared(Rc::new(
        |buffer, from, to| {
            let buffer = purust_buffer_unbox(&buffer);
            let from = purust_encoding_from_name(&from.unwrap_string());
            let to = purust_encoding_from_name(&to.unwrap_string());
            let decoded = purust_encoding_decode(from, &buffer.bytes());
            purust_buffer_box(purust_buffer_from_bytes(purust_encoding_encode(to, &decoded)))
        },
    )))
}
