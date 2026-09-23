// ST buffers alias the mutable buffer representation: the PureScript module
// `unsafeCoerce`s the mutable FFIs, exactly like `Node.Buffer` does.
pub type STBuffer = Purs_Node_Buffer_Immutable::ImmutableBuffer;
