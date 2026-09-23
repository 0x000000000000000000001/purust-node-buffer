pub fn Node_Buffer_Constants_inspectMaxBytes() -> crate::UnknownType {
    crate::Value::Func1(purust_core::Func1::Static(|_| crate::mk_int(50)))
}

// Node's documented upper bounds for one buffer and one string.
pub fn Node_Buffer_Constants_maxLength() -> i64 {
    9007199254740991
}

pub fn Node_Buffer_Constants_maxStringLength() -> i64 {
    536870888
}
