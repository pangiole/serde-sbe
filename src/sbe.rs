//! The SBE *schema*: Rust types that model an SBE 1.0 message schema.
//!
//! An SBE message is **schema-driven**: nothing on the wire says what a byte
//! means, so the receiver must be handed the same schema the sender used. This
//! module gives that schema a Rust shape, totally equivalent to the XML
//! specification of the SBE 1.0 standard.
//!
//! This module is exposed publicly as `serde_sbe::sbe`. The Rust types below
//! mirror the XML elements of the normative SBE 1.0
//! [`sbe.xsd`](https://raw.githubusercontent.com/FIXTradingCommunity/fix-simple-binary-encoding/refs/heads/master/v1-0-STANDARD/resources/sbe.xsd)
//! specification (a copy is bundled alongside this module as `sbe.xsd`)
//! one-for-one:
//!
//! | XML element              | Rust type                     |
//! |------------------------- |-------------------------------|
//! | `<messageSchema>`        | [`MessageSchema`]             |
//! | `<types>`                | `&[`[`Encoding`]`]`           |
//! | `<type>`                 | [`SimpleType`]                |
//! | `<composite>`            | [`CompositeType`]             |
//! | `<enum>` / `<validValue>` | [`EnumType`] / [`ValidValue`] |
//! | `<set>` / `<choice>`     | [`SetType`] / [`Choice`]      |
//! | `<ref>`                  | [`RefType`]                   |
//! | `<message>`              | [`Message`]                   |
//! | `<field>`                | [`Field`]                     |
//! | `<group>`                | [`Group`]                     |
//! | `<data>`                 | [`Data`]                      |
//!
//! A `<composite>` may nest other composites, so [`CompositeMember`] has its
//! own `Composite` variant. In the XSD a `<data>` element reuses the same
//! `fieldType` as a `<field>`; [`Data`] keeps only the metadata that is
//! meaningful for a variable-length field.
//!
//! # `no_std` and allocation
//!
//! Our Rust schema borrows its names and collections from the caller (via life-timed
//! string slices `&'a str` and array slices `&'a [T]`) instead of owning them, so
//! it allocates nothing and is available on every target, including strict `no_std`
//! environments. The caller keeps the borrowed strings and slices alive for as long
//! as the schema is used; a zero-copy XML reader, for example, can borrow them straight
//! out of the document it was handed.
//!
//! # Offsets, sizes, and resolution
//!
//! The types store the schema *as written*: every field mirrors an XML element or
//! attribute, and nothing more. References between a message and its encodings are
//! kept by name ([`Field::type_name`], [`Data::type_name`]); resolving them,
//! computing composite sizes and applying `offset` attributes is left to the
//! encoder/decoder. Range attributes (`minValue`, `maxValue`, `nullValue`) are
//! modelled as `i64`, which covers the integer encodings.


// ===============================================================================
//  T H E   S C H E M A   R O O T
// ===============================================================================

/// Represents a complete SBE schema definition; it corresponds to the
/// `<sbe:messageSchema>` root element of the XML document.
///
/// One SBE schema bundles together:
/// - what gets serialized to the message header, corresponding to the attributes
///   of the `<sbe:messageSchema>` root element;
/// - the shared encoding catalogue, corresponding to the `<types>` element;
/// - the message templates, corresponding to the `<message>` elements.
///
/// # Examples
///
/// Only `id` and `version` are mandatory; everything else defaults to the
/// standard values (little-endian, the `messageHeader` header, and empty
/// encoding/message catalogues):
///
/// ```
/// use serde_sbe::sbe::{MessageSchema, ByteOrder};
///
/// let bare = MessageSchema::new(1, 0);
/// assert_eq!(bare.byte_order, ByteOrder::LittleEndian);
/// assert_eq!(bare.header_type, "messageHeader");
/// assert!(bare.types.is_empty() && bare.messages.is_empty());
/// ```
///
/// The optional attributes are set with consuming `with_*` builders:
///
/// ```
/// use serde_sbe::sbe::{MessageSchema, ByteOrder};
///
/// let schema = MessageSchema::new(1, 0)
///     .with_byte_order(ByteOrder::BigEndian)
///     .with_package("example.heartbeat")
///     .with_semantic_version("1.2")
///     .with_description("A minimal heartbeat schema");
/// assert_eq!(schema.byte_order, ByteOrder::BigEndian);
/// assert_eq!(schema.package, Some("example.heartbeat"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageSchema<'a> {
    /// Unique schema identifier, carried as `schemaId` in every message header.
    pub id: u16,

    /// Schema version, carried in every message header; the initial version is 0.
    pub version: u32,

    /// Byte order of every multibyte numeric encoding in the schema (defaults
    /// to little-endian).
    ///
    /// Single-octet encodings (`char`, `int8`, `uint8`) are unaffected, and the
    /// payload of a variable-length encoding (`varData`, `varString`) is an
    /// opaque run of octets with no byte order of its own. A variable-length
    /// field's fixed-width length prefix (`uint32` in SBE 1.0) *does* follow
    /// this byte order.
    pub byte_order: ByteOrder,

    /// The name of the message-header encoding; an encoding of this name must be
    /// declared under `<types>`. Defaults to `messageHeader`.
    pub header_type: &'a str,
    
    /// The shared encoding catalogue, corresponding to the `<types>` element
    /// (simple types, composites, enums and sets).
    pub types: &'a [Encoding<'a>],

    /// The message templates, corresponding to the `<message>` elements, keyed by
    /// template id at runtime.
    pub messages: &'a [Message<'a>],

    /// Package/namespace of the schema, if declared (the `package` attribute).
    pub package: Option<&'a str>,

    /// Application-layer specification version, such as `FIX.5.0SP2`.
    pub semantic_version: Option<&'a str>,

    /// Free-form documentation, if declared.
    pub description: Option<&'a str>,
}


impl<'a> MessageSchema<'a> {
    /// Create an empty schema with the standard defaults.
    ///
    /// The returned schema borrows nothing: its encoding catalogue and message
    /// templates are empty slices, its byte order is little-endian, and its
    /// header name is the standard `messageHeader`. Populate [`Self::types`] and
    /// [`Self::messages`] through [`Self::with_types`] and [`Self::with_messages`].
    pub fn new(id: u16, version: u32) -> Self {
        Self {
            package: None,
            id,
            version,
            semantic_version: None,
            byte_order: ByteOrder::default(),
            header_type: "messageHeader",
            description: None,
            types: &[],
            messages: &[],
        }
    }

    /// Set the byte order of every multibyte numeric encoding.
    #[must_use]
    pub fn with_byte_order(mut self, byte_order: ByteOrder) -> Self {
        self.byte_order = byte_order;
        self
    }

    /// Set the name of the message-header encoding.
    #[must_use]
    pub fn with_header_type(mut self, header_type: &'a str) -> Self {
        self.header_type = header_type;
        self
    }

    /// Set the shared encoding catalogue (the `<types>` element).
    #[must_use]
    pub fn with_types(mut self, types: &'a [Encoding<'a>]) -> Self {
        self.types = types;
        self
    }

    /// Set the message templates (the `<message>` elements).
    #[must_use]
    pub fn with_messages(mut self, messages: &'a [Message<'a>]) -> Self {
        self.messages = messages;
        self
    }

    /// Set the package/namespace of the schema.
    #[must_use]
    pub fn with_package(mut self, package: &'a str) -> Self {
        self.package = Some(package);
        self
    }

    /// Set the application-layer specification version.
    #[must_use]
    pub fn with_semantic_version(mut self, semantic_version: &'a str) -> Self {
        self.semantic_version = Some(semantic_version);
        self
    }

    /// Set the free-form documentation.
    #[must_use]
    pub fn with_description(mut self, description: &'a str) -> Self {
        self.description = Some(description);
        self
    }
}

/// The byte order declared once at the root of a schema and applied to every
/// fixed-width encoding in it.
///
/// This is a value parsed from the `byteOrder` attribute of the `<sbe:messageSchema>`
/// root element. It is the single source of truth for the wire layout: the
/// serializer reads it at runtime to decide whether each multibyte value is
/// written least-significant or most-significant octet first.
///
/// # Examples
///
/// Little-endian is the default:
///
/// ```
/// use serde_sbe::sbe::ByteOrder;
///
/// assert_eq!(ByteOrder::default(), ByteOrder::LittleEndian);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ByteOrder {
    /// Least-significant octet first. The SBE default.
    #[default]
    LittleEndian,
    /// Most-significant octet first ("network" order).
    BigEndian,
}



// ===============================================================================
//  E N C O D I N G S
// ===============================================================================

/// One of the encoding kinds that a `<types>` element may declare, describing how
/// a value is encoded on the wire.
///
/// # Examples
///
/// An encoding wraps one of the four kinds; each variant holds its own
/// symbolic name:
///
/// ```
/// use serde_sbe::sbe::{Encoding, PrimitiveType, SimpleType};
///
/// let encoding = Encoding::Simple(SimpleType::new("qty", PrimitiveType::UInt32));
/// assert!(matches!(&encoding, Encoding::Simple(t) if t.name == "qty"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Encoding<'a> {
    /// A simple encoding corresponding to the `<type>` element of the XML document.
    Simple(SimpleType<'a>),
    /// A composite encoding corresponding to the `<composite>` element of the XML document.
    Composite(CompositeType<'a>),
    /// An enumerative encoding corresponding to the `<enum>` element of the XML document.
    Enum(EnumType<'a>),
    /// A set encoding corresponding to the `<set>` element of the XML document.
    Set(SetType<'a>),
}


/// A simple encoding declared by a `<type>` element: a scalar, a fixed-length
/// array, or a variable-length `varData` block.
///
/// # Examples
///
/// A required scalar — `length` defaults to `1`, so no builders are needed:
///
/// ```
/// use serde_sbe::sbe::{PrimitiveType, SimpleType};
///
/// let price = SimpleType::new("price", PrimitiveType::Int64);
/// assert_eq!(price.length, 1);
/// assert_eq!(price.primitive_type, PrimitiveType::Int64);
/// ```
///
/// Optional attributes are set with consuming `with_*` builders; `length == 0`
/// marks a variable-length encoding:
///
/// ```
/// use serde_sbe::sbe::{PrimitiveType, SimpleType};
///
/// let symbol = SimpleType::new("symbol", PrimitiveType::Char)
///     .with_length(8)
///     .with_character_encoding("ASCII")
///     .with_description("Ticker symbol");
/// assert_eq!(symbol.length, 8);
/// assert_eq!(symbol.character_encoding, Some("ASCII"));
///
/// let blob = SimpleType::new("varData", PrimitiveType::UInt8).with_length(0);
/// assert_eq!(blob.length, 0);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimpleType<'a> {
    /// Symbolic name, unique among all encodings in the schema.
    pub name: &'a str,
    /// The primitive element type.
    pub primitive_type: PrimitiveType,
    /// Number of elements. `0` marks a variable-length encoding (`varData`);
    /// any other value is a fixed-length array.
    pub length: usize,
    /// Whether the encoding is required, optional or constant.
    pub presence: Presence,
    /// Byte offset from the start of the enclosing composite, if pinned.
    pub offset: Option<usize>,
    /// Cross-reference to a `<validValue>` for a constant member, in the form
    /// `enum-name.valid-value-name`.
    pub value_ref: Option<&'a str>,
    /// Text content of a `presence="constant"` type (e.g. `"9000"`).
    pub constant: Option<&'a str>,
    /// The FIX semantic type, if any.
    pub semantic_type: Option<&'a str>,
    /// Character encoding of a character array (`ASCII`, `UTF-8`, ...).
    pub character_encoding: Option<&'a str>,
    /// Lowest valid value, for numeric encodings.
    pub min_value: Option<i64>,
    /// Highest valid value, for numeric encodings.
    pub max_value: Option<i64>,
    /// The null sentinel, for optional numeric encodings.
    pub null_value: Option<i64>,
    /// Schema version in which this encoding first appeared.
    pub since_version: u32,
    /// Schema version in which this encoding was deprecated, if any.
    pub deprecated: Option<u32>,
    /// Free-form documentation from the schema.
    pub description: Option<&'a str>,
}

impl<'a> SimpleType<'a> {
    /// Create a required, scalar (`length == 1`) simple type with no range
    /// restrictions.
    pub const fn new(name: &'a str, primitive_type: PrimitiveType) -> Self {
        Self {
            name,
            primitive_type,
            length: 1,
            presence: Presence::Required,
            offset: None,
            value_ref: None,
            constant: None,
            semantic_type: None,
            character_encoding: None,
            min_value: None,
            max_value: None,
            null_value: None,
            since_version: 0,
            deprecated: None,
            description: None,
        }
    }

    /// Set the number of elements (`0` marks a variable-length encoding;
    /// any other value is a fixed-length array).
    #[must_use]
    pub fn with_length(mut self, length: usize) -> Self {
        self.length = length;
        self
    }

    /// Set whether the encoding is required, optional or constant.
    #[must_use]
    pub fn with_presence(mut self, presence: Presence) -> Self {
        self.presence = presence;
        self
    }

    /// Set the byte offset from the start of the enclosing composite.
    #[must_use]
    pub fn with_offset(mut self, offset: usize) -> Self {
        self.offset = Some(offset);
        self
    }

    /// Set the `enum-name.valid-value-name` cross-reference.
    #[must_use]
    pub fn with_value_ref(mut self, value_ref: &'a str) -> Self {
        self.value_ref = Some(value_ref);
        self
    }

    /// Set the constant value text.
    #[must_use]
    pub fn with_constant(mut self, constant: &'a str) -> Self {
        self.constant = Some(constant);
        self
    }

    /// Set the FIX semantic type.
    #[must_use]
    pub fn with_semantic_type(mut self, semantic_type: &'a str) -> Self {
        self.semantic_type = Some(semantic_type);
        self
    }

    /// Set the character encoding of a character array.
    #[must_use]
    pub fn with_character_encoding(mut self, character_encoding: &'a str) -> Self {
        self.character_encoding = Some(character_encoding);
        self
    }

    /// Set the lowest valid value.
    #[must_use]
    pub fn with_min_value(mut self, min_value: i64) -> Self {
        self.min_value = Some(min_value);
        self
    }

    /// Set the highest valid value.
    #[must_use]
    pub fn with_max_value(mut self, max_value: i64) -> Self {
        self.max_value = Some(max_value);
        self
    }

    /// Set the null sentinel.
    #[must_use]
    pub fn with_null_value(mut self, null_value: i64) -> Self {
        self.null_value = Some(null_value);
        self
    }

    /// Set the schema version in which this encoding first appeared.
    #[must_use]
    pub fn with_since_version(mut self, since_version: u32) -> Self {
        self.since_version = since_version;
        self
    }

    /// Set the schema version in which this encoding was deprecated.
    #[must_use]
    pub fn with_deprecated(mut self, deprecated: u32) -> Self {
        self.deprecated = Some(deprecated);
        self
    }

    /// Set the free-form documentation.
    #[must_use]
    pub fn with_description(mut self, description: &'a str) -> Self {
        self.description = Some(description);
        self
    }
}

// -----


/// How the presence of a field or composite member is represented on the wire.
///
/// # Examples
///
/// `Required` is the default:
///
/// ```
/// use serde_sbe::sbe::Presence;
///
/// assert_eq!(Presence::default(), Presence::Required);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Presence {
    /// Always present (the SBE default). Contributes its bytes to the block.
    #[default]
    Required,
    /// Optional. Absence is signalled by a type-specific null value.
    Optional,
    /// Constant. The value is fixed by the schema and occupies no bytes.
    Constant,
}

/// The primitive (scalar) encodings defined by SBE 1.0.
///
/// # Examples
///
/// Each variant is one of the fixed-width scalar types SBE defines:
///
/// ```
/// use serde_sbe::sbe::{PrimitiveType, SimpleType};
///
/// let qty = SimpleType::new("qty", PrimitiveType::UInt32);
/// assert_eq!(qty.primitive_type, PrimitiveType::UInt32);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimitiveType {
    /// A single US-ASCII octet (not a Rust `char`).
    Char,
    /// Signed 8-bit integer.
    Int8,
    /// Unsigned 8-bit integer.
    UInt8,
    /// Signed 16-bit integer.
    Int16,
    /// Unsigned 16-bit integer.
    UInt16,
    /// Signed 32-bit integer.
    Int32,
    /// Unsigned 32-bit integer.
    UInt32,
    /// Signed 64-bit integer.
    Int64,
    /// Unsigned 64-bit integer.
    UInt64,
    /// IEEE 754 single precision.
    Float,
    /// IEEE 754 double precision.
    Double,
}

/// The scalar encoding backing an [`EnumType`] or [`SetType`], named by the
/// `encodingType` attribute.
///
/// In the XSD `encodingType` is a symbolic name that must match a declared
/// `<type>`; primitive names such as `uint8` are also accepted, as a convenience,
/// for the fixed-width scalar types.
///
/// # Examples
///
/// The scalar is either a primitive used directly or the name of a declared
/// `<type>`:
///
/// ```
/// use serde_sbe::sbe::{EncodingType, PrimitiveType};
///
/// let inline = EncodingType::Primitive(PrimitiveType::UInt8);
/// let named = EncodingType::Named("qty");
/// assert!(matches!(inline, EncodingType::Primitive(PrimitiveType::UInt8)));
/// assert!(matches!(named, EncodingType::Named("qty")));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EncodingType<'a> {
    /// A primitive type used directly (e.g. `encodingType="uint8"`).
    Primitive(PrimitiveType),
    /// A reference to a named `<type>`.
    Named(&'a str),
}


/// A single `<validValue>` of an enumeration.
///
/// # Examples
///
/// Only the name and code are mandatory; the rest are optional builders:
///
/// ```
/// use serde_sbe::sbe::ValidValue;
///
/// let buy = ValidValue::new("Buy", 1).with_description("Buy side");
/// assert_eq!(buy.value, 1);
/// assert_eq!(buy.since_version, 0);
/// assert_eq!(buy.description, Some("Buy side"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidValue<'a> {
    /// Symbolic name of the value, unique within its enumeration.
    pub name: &'a str,
    /// The integer code carried on the wire.
    pub value: i64,
    /// Free-form documentation from the schema.
    pub description: Option<&'a str>,
    /// Schema version in which this value first appeared.
    pub since_version: u32,
    /// Schema version in which this value was deprecated, if any.
    pub deprecated: Option<u32>,
}

impl<'a> ValidValue<'a> {
    /// Create a value with the given integer code.
    pub fn new(name: &'a str, value: i64) -> Self {
        Self {
            name,
            value,
            description: None,
            since_version: 0,
            deprecated: None,
        }
    }

    /// Set the free-form documentation.
    #[must_use]
    pub fn with_description(mut self, description: &'a str) -> Self {
        self.description = Some(description);
        self
    }

    /// Set the schema version in which this value first appeared.
    #[must_use]
    pub fn with_since_version(mut self, since_version: u32) -> Self {
        self.since_version = since_version;
        self
    }

    /// Set the schema version in which this value was deprecated.
    #[must_use]
    pub fn with_deprecated(mut self, deprecated: u32) -> Self {
        self.deprecated = Some(deprecated);
        self
    }
}

/// An enumeration encoding declared by an `<enum>` element.
///
/// # Examples
///
/// An enumeration needs a name and the scalar that backs it; the accepted
/// values are a `with_*` builder:
///
/// ```
/// use serde_sbe::sbe::{EncodingType, EnumType, PrimitiveType, ValidValue};
///
/// let values = [ValidValue::new("Buy", 1), ValidValue::new("Sell", 2)];
/// let side = EnumType::new("Side", EncodingType::Primitive(PrimitiveType::UInt8))
///     .with_valid_values(&values)
///     .with_semantic_type("Side");
/// assert_eq!(side.valid_values.len(), 2);
/// assert_eq!(side.semantic_type, Some("Side"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumType<'a> {
    /// Symbolic name, unique among all encodings in the schema.
    pub name: &'a str,
    /// The scalar type that backs the enumeration's codes.
    pub encoding_type: EncodingType<'a>,
    /// The accepted values, in schema order.
    pub valid_values: &'a [ValidValue<'a>],
    /// Byte offset from the start of the enclosing composite, if pinned.
    pub offset: Option<usize>,
    /// The FIX semantic type, if any.
    pub semantic_type: Option<&'a str>,
    /// Schema version in which this enumeration first appeared.
    pub since_version: u32,
    /// Schema version in which this enumeration was deprecated, if any.
    pub deprecated: Option<u32>,
    /// Free-form documentation from the schema.
    pub description: Option<&'a str>,
}

impl<'a> EnumType<'a> {
    /// Create an enumeration backed by `encoding_type` with no values.
    pub fn new(name: &'a str, encoding_type: EncodingType<'a>) -> Self {
        Self {
            name,
            encoding_type,
            valid_values: &[],
            offset: None,
            semantic_type: None,
            since_version: 0,
            deprecated: None,
            description: None,
        }
    }

    /// Set the accepted values, in schema order.
    #[must_use]
    pub fn with_valid_values(mut self, valid_values: &'a [ValidValue<'a>]) -> Self {
        self.valid_values = valid_values;
        self
    }

    /// Set the byte offset from the start of the enclosing composite.
    #[must_use]
    pub fn with_offset(mut self, offset: usize) -> Self {
        self.offset = Some(offset);
        self
    }

    /// Set the FIX semantic type.
    #[must_use]
    pub fn with_semantic_type(mut self, semantic_type: &'a str) -> Self {
        self.semantic_type = Some(semantic_type);
        self
    }

    /// Set the schema version in which this enumeration first appeared.
    #[must_use]
    pub fn with_since_version(mut self, since_version: u32) -> Self {
        self.since_version = since_version;
        self
    }

    /// Set the schema version in which this enumeration was deprecated.
    #[must_use]
    pub fn with_deprecated(mut self, deprecated: u32) -> Self {
        self.deprecated = Some(deprecated);
        self
    }

    /// Set the free-form documentation.
    #[must_use]
    pub fn with_description(mut self, description: &'a str) -> Self {
        self.description = Some(description);
        self
    }
}

/// A single `<choice>` (bit position) of a multi-value set.
///
/// # Examples
///
/// Only the name and bit index are mandatory; documentation is an optional
/// builder:
///
/// ```
/// use serde_sbe::sbe::Choice;
///
/// let urgent = Choice::new("Urgent", 0).with_description("Urgent delivery");
/// assert_eq!(urgent.bit_index, 0);
/// assert_eq!(urgent.description, Some("Urgent delivery"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice<'a> {
    /// Symbolic name of the choice, unique within its set.
    pub name: &'a str,
    /// Zero-based bit index, counting from the least-significant bit.
    pub bit_index: u8,
    /// Free-form documentation from the schema.
    pub description: Option<&'a str>,
    /// Schema version in which this choice first appeared.
    pub since_version: u32,
    /// Schema version in which this choice was deprecated, if any.
    pub deprecated: Option<u32>,
}

impl<'a> Choice<'a> {
    /// Create a bit choice at `bit_index`.
    pub fn new(name: &'a str, bit_index: u8) -> Self {
        Self {
            name,
            bit_index,
            description: None,
            since_version: 0,
            deprecated: None,
        }
    }

    /// Set the free-form documentation.
    #[must_use]
    pub fn with_description(mut self, description: &'a str) -> Self {
        self.description = Some(description);
        self
    }

    /// Set the schema version in which this choice first appeared.
    #[must_use]
    pub fn with_since_version(mut self, since_version: u32) -> Self {
        self.since_version = since_version;
        self
    }

    /// Set the schema version in which this choice was deprecated.
    #[must_use]
    pub fn with_deprecated(mut self, deprecated: u32) -> Self {
        self.deprecated = Some(deprecated);
        self
    }
}

/// A multi-value choice (bitset) encoding declared by a `<set>` element.
///
/// # Examples
///
/// A set needs a name and the unsigned scalar that backs its bitset; the bit
/// choices are a `with_*` builder:
///
/// ```
/// use serde_sbe::sbe::{Choice, EncodingType, PrimitiveType, SetType};
///
/// let choices = [Choice::new("Urgent", 0), Choice::new("Confirmed", 1)];
/// let flags = SetType::new("Flags", EncodingType::Primitive(PrimitiveType::UInt8))
///     .with_choices(&choices);
/// assert_eq!(flags.choices.len(), 2);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetType<'a> {
    /// Symbolic name, unique among all encodings in the schema.
    pub name: &'a str,
    /// The unsigned integer type that backs the bitset.
    pub encoding_type: EncodingType<'a>,
    /// The bit choices, in schema order.
    pub choices: &'a [Choice<'a>],
    /// Byte offset from the start of the enclosing composite, if pinned.
    pub offset: Option<usize>,
    /// The FIX semantic type, if any.
    pub semantic_type: Option<&'a str>,
    /// Schema version in which this set first appeared.
    pub since_version: u32,
    /// Schema version in which this set was deprecated, if any.
    pub deprecated: Option<u32>,
    /// Free-form documentation from the schema.
    pub description: Option<&'a str>,
}

impl<'a> SetType<'a> {
    /// Create a bitset backed by `encoding_type` with no choices.
    pub fn new(name: &'a str, encoding_type: EncodingType<'a>) -> Self {
        Self {
            name,
            encoding_type,
            choices: &[],
            offset: None,
            semantic_type: None,
            since_version: 0,
            deprecated: None,
            description: None,
        }
    }

    /// Set the bit choices, in schema order.
    #[must_use]
    pub fn with_choices(mut self, choices: &'a [Choice<'a>]) -> Self {
        self.choices = choices;
        self
    }

    /// Set the byte offset from the start of the enclosing composite.
    #[must_use]
    pub fn with_offset(mut self, offset: usize) -> Self {
        self.offset = Some(offset);
        self
    }

    /// Set the FIX semantic type.
    #[must_use]
    pub fn with_semantic_type(mut self, semantic_type: &'a str) -> Self {
        self.semantic_type = Some(semantic_type);
        self
    }

    /// Set the schema version in which this set first appeared.
    #[must_use]
    pub fn with_since_version(mut self, since_version: u32) -> Self {
        self.since_version = since_version;
        self
    }

    /// Set the schema version in which this set was deprecated.
    #[must_use]
    pub fn with_deprecated(mut self, deprecated: u32) -> Self {
        self.deprecated = Some(deprecated);
        self
    }

    /// Set the free-form documentation.
    #[must_use]
    pub fn with_description(mut self, description: &'a str) -> Self {
        self.description = Some(description);
        self
    }
}

/// A `<ref>` member of a composite: a reference to another named encoding.
///
/// # Examples
///
/// A reference needs the member name and the referenced encoding's name; the
/// offset is an optional builder:
///
/// ```
/// use serde_sbe::sbe::RefType;
///
/// let reference = RefType::new("Symbol", "idString").with_offset(4);
/// assert_eq!(reference.type_name, "idString");
/// assert_eq!(reference.offset, Some(4));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefType<'a> {
    /// The member name inside the composite.
    pub name: &'a str,
    /// The name of the referenced encoding in `<types>`.
    pub type_name: &'a str,
    /// Byte offset from the start of the enclosing composite, if pinned.
    pub offset: Option<usize>,
    /// Schema version in which this reference first appeared.
    pub since_version: u32,
    /// Schema version in which this reference was deprecated, if any.
    pub deprecated: Option<u32>,
}

impl<'a> RefType<'a> {
    /// Create an unpinned reference to the encoding named `type_name`.
    pub fn new(name: &'a str, type_name: &'a str) -> Self {
        Self {
            name,
            type_name,
            offset: None,
            since_version: 0,
            deprecated: None,
        }
    }

    /// Set the byte offset from the start of the enclosing composite.
    #[must_use]
    pub fn with_offset(mut self, offset: usize) -> Self {
        self.offset = Some(offset);
        self
    }

    /// Set the schema version in which this reference first appeared.
    #[must_use]
    pub fn with_since_version(mut self, since_version: u32) -> Self {
        self.since_version = since_version;
        self
    }

    /// Set the schema version in which this reference was deprecated.
    #[must_use]
    pub fn with_deprecated(mut self, deprecated: u32) -> Self {
        self.deprecated = Some(deprecated);
        self
    }
}

/// A member of a [`CompositeType`], in schema order.
///
/// # Examples
///
/// Each variant wraps one kind of member; the most common is an inline simple
/// type, and a `<ref>` points at another named encoding:
///
/// ```
/// use serde_sbe::sbe::{CompositeMember, PrimitiveType, RefType, SimpleType};
///
/// let inline = CompositeMember::Type(SimpleType::new("blockLength", PrimitiveType::UInt16));
/// let reference = CompositeMember::Ref(RefType::new("Symbol", "idString"));
/// assert!(matches!(inline, CompositeMember::Type(_)));
/// assert!(matches!(reference, CompositeMember::Ref(_)));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompositeMember<'a> {
    /// An inline `<type>` member.
    Type(SimpleType<'a>),
    /// An inline `<enum>` member.
    Enum(EnumType<'a>),
    /// An inline `<set>` member.
    Set(SetType<'a>),
    /// An inline nested `<composite>` member.
    Composite(CompositeType<'a>),
    /// A `<ref>` to another named encoding.
    Ref(RefType<'a>),
}

/// A composite encoding declared by a `<composite>` element.
///
/// # Examples
///
/// A composite needs only a name; its members are a `with_*` builder, in wire
/// order:
///
/// ```
/// use serde_sbe::sbe::{CompositeMember, CompositeType, PrimitiveType, SimpleType};
///
/// let members = [
///     CompositeMember::Type(SimpleType::new("blockLength", PrimitiveType::UInt16)),
///     CompositeMember::Type(SimpleType::new("templateId", PrimitiveType::UInt16)),
/// ];
/// let header = CompositeType::new("messageHeader")
///     .with_members(&members)
///     .with_description("Standard header");
/// assert_eq!(header.members.len(), 2);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompositeType<'a> {
    /// Symbolic name, unique among all encodings in the schema.
    pub name: &'a str,
    /// The members, in the fixed order they appear on the wire.
    pub members: &'a [CompositeMember<'a>],
    /// Byte offset from the start of the enclosing composite, if pinned.
    pub offset: Option<usize>,
    /// The FIX semantic type, if any.
    pub semantic_type: Option<&'a str>,
    /// Schema version in which this composite first appeared.
    pub since_version: u32,
    /// Schema version in which this composite was deprecated, if any.
    pub deprecated: Option<u32>,
    /// Free-form documentation from the schema.
    pub description: Option<&'a str>,
}

impl<'a> CompositeType<'a> {
    /// Create an empty, unpinned composite.
    pub fn new(name: &'a str) -> Self {
        Self {
            name,
            members: &[],
            offset: None,
            semantic_type: None,
            since_version: 0,
            deprecated: None,
            description: None,
        }
    }

    /// Set the members, in the fixed order they appear on the wire.
    #[must_use]
    pub fn with_members(mut self, members: &'a [CompositeMember<'a>]) -> Self {
        self.members = members;
        self
    }

    /// Set the byte offset from the start of the enclosing composite.
    #[must_use]
    pub fn with_offset(mut self, offset: usize) -> Self {
        self.offset = Some(offset);
        self
    }

    /// Set the FIX semantic type.
    #[must_use]
    pub fn with_semantic_type(mut self, semantic_type: &'a str) -> Self {
        self.semantic_type = Some(semantic_type);
        self
    }

    /// Set the schema version in which this composite first appeared.
    #[must_use]
    pub fn with_since_version(mut self, since_version: u32) -> Self {
        self.since_version = since_version;
        self
    }

    /// Set the schema version in which this composite was deprecated.
    #[must_use]
    pub fn with_deprecated(mut self, deprecated: u32) -> Self {
        self.deprecated = Some(deprecated);
        self
    }

    /// Set the free-form documentation.
    #[must_use]
    pub fn with_description(mut self, description: &'a str) -> Self {
        self.description = Some(description);
        self
    }
}

// ===============================================================================
//  M E S S A G E S
// ===============================================================================

/// A fixed-length `<field>` of a message or repeating group.
///
/// # Examples
///
/// A field needs a name, an id and a type; it is `required` and unpinned by
/// default:
///
/// ```
/// use serde_sbe::sbe::{Field, Presence};
///
/// let seq = Field::new("SeqNum", 34, "uint32");
/// assert_eq!(seq.presence, Presence::Required);
/// assert_eq!(seq.offset, None);
/// ```
///
/// Presence, offsets and semantic metadata are set with `with_*` builders:
///
/// ```
/// use serde_sbe::sbe::{Field, Presence};
///
/// let price = Field::new("Price", 44, "price")
///     .with_presence(Presence::Optional)
///     .with_offset(4)
///     .with_semantic_type("Price");
/// assert_eq!(price.presence, Presence::Optional);
/// assert_eq!(price.offset, Some(4));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field<'a> {
    /// Field name, unique within its message or group.
    pub name: &'a str,
    /// FIX field tag (or a local id), unique within its message or group.
    pub id: u16,
    /// The name of the encoding (from `<types>`) used by this field.
    pub type_name: &'a str,
    /// Whether the field is required, optional or constant.
    pub presence: Presence,
    /// Byte offset from the start of the block, if pinned.
    pub offset: Option<usize>,
    /// Cross-reference to a `<validValue>` for a constant field, in the form
    /// `enum-name.valid-value-name`.
    pub value_ref: Option<&'a str>,
    /// Epoch of a timestamp field; `None` means the default (`unix`).
    pub epoch: Option<&'a str>,
    /// Time unit of a timestamp field; `None` means the default (`nanosecond`).
    pub time_unit: Option<&'a str>,
    /// The FIX semantic type, if any.
    pub semantic_type: Option<&'a str>,
    /// Schema version in which this field first appeared.
    pub since_version: u32,
    /// Schema version in which this field was deprecated, if any.
    pub deprecated: Option<u32>,
    /// Free-form documentation from the schema.
    pub description: Option<&'a str>,
}

impl<'a> Field<'a> {
    /// Create a required, unpinned field.
    pub fn new(name: &'a str, id: u16, type_name: &'a str) -> Self {
        Self {
            name,
            id,
            type_name,
            presence: Presence::Required,
            offset: None,
            value_ref: None,
            epoch: None,
            time_unit: None,
            semantic_type: None,
            since_version: 0,
            deprecated: None,
            description: None,
        }
    }

    /// Set whether the field is required, optional or constant.
    #[must_use]
    pub fn with_presence(mut self, presence: Presence) -> Self {
        self.presence = presence;
        self
    }

    /// Set the byte offset from the start of the block.
    #[must_use]
    pub fn with_offset(mut self, offset: usize) -> Self {
        self.offset = Some(offset);
        self
    }

    /// Set the `enum-name.valid-value-name` cross-reference.
    #[must_use]
    pub fn with_value_ref(mut self, value_ref: &'a str) -> Self {
        self.value_ref = Some(value_ref);
        self
    }

    /// Set the epoch of a timestamp field.
    #[must_use]
    pub fn with_epoch(mut self, epoch: &'a str) -> Self {
        self.epoch = Some(epoch);
        self
    }

    /// Set the time unit of a timestamp field.
    #[must_use]
    pub fn with_time_unit(mut self, time_unit: &'a str) -> Self {
        self.time_unit = Some(time_unit);
        self
    }

    /// Set the FIX semantic type.
    #[must_use]
    pub fn with_semantic_type(mut self, semantic_type: &'a str) -> Self {
        self.semantic_type = Some(semantic_type);
        self
    }

    /// Set the schema version in which this field first appeared.
    #[must_use]
    pub fn with_since_version(mut self, since_version: u32) -> Self {
        self.since_version = since_version;
        self
    }

    /// Set the schema version in which this field was deprecated.
    #[must_use]
    pub fn with_deprecated(mut self, deprecated: u32) -> Self {
        self.deprecated = Some(deprecated);
        self
    }

    /// Set the free-form documentation.
    #[must_use]
    pub fn with_description(mut self, description: &'a str) -> Self {
        self.description = Some(description);
        self
    }
}

/// A variable-length `<data>` field.
///
/// # Examples
///
/// A data field needs a name, an id and a variable-length type; the remaining
/// metadata is optional:
///
/// ```
/// use serde_sbe::sbe::Data;
///
/// let text = Data::new("Text", 58, "varStringEncoding")
///     .with_semantic_type("String")
///     .with_description("Free text");
/// assert_eq!(text.id, 58);
/// assert_eq!(text.semantic_type, Some("String"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Data<'a> {
    /// Field name, unique within its message or group.
    pub name: &'a str,
    /// FIX field tag (or a local id), unique within its message or group.
    pub id: u16,
    /// The name of the variable-length encoding (a `varData` `<type>` or a
    /// `varString` composite).
    pub type_name: &'a str,
    /// The FIX semantic type, if any.
    pub semantic_type: Option<&'a str>,
    /// Schema version in which this field first appeared.
    pub since_version: u32,
    /// Schema version in which this field was deprecated, if any.
    pub deprecated: Option<u32>,
    /// Free-form documentation from the schema.
    pub description: Option<&'a str>,
}

impl<'a> Data<'a> {
    /// Create a variable-length data field.
    pub fn new(name: &'a str, id: u16, type_name: &'a str) -> Self {
        Self {
            name,
            id,
            type_name,
            semantic_type: None,
            since_version: 0,
            deprecated: None,
            description: None,
        }
    }

    /// Set the FIX semantic type.
    #[must_use]
    pub fn with_semantic_type(mut self, semantic_type: &'a str) -> Self {
        self.semantic_type = Some(semantic_type);
        self
    }

    /// Set the schema version in which this field first appeared.
    #[must_use]
    pub fn with_since_version(mut self, since_version: u32) -> Self {
        self.since_version = since_version;
        self
    }

    /// Set the schema version in which this field was deprecated.
    #[must_use]
    pub fn with_deprecated(mut self, deprecated: u32) -> Self {
        self.deprecated = Some(deprecated);
        self
    }

    /// Set the free-form documentation.
    #[must_use]
    pub fn with_description(mut self, description: &'a str) -> Self {
        self.description = Some(description);
        self
    }
}

/// A repeating `<group>` of a message or another group.
///
/// A group is itself a block: it opens with a group-dimension encoding giving
/// the entry count, then `numInGroup` consecutive entries. Each entry has the
/// fixed `block_length`, followed by the entry's own nested groups and data.
///
/// # Examples
///
/// A group defaults to the standard `groupSizeEncoding` dimension encoding and
/// a zero entry length:
///
/// ```
/// use serde_sbe::sbe::Group;
///
/// let empty = Group::new("Parties", 10);
/// assert_eq!(empty.dimension_type, "groupSizeEncoding");
/// assert_eq!(empty.block_length, 0);
/// ```
///
/// Entry fields, nested groups and data are added with `with_*` builders:
///
/// ```
/// use serde_sbe::sbe::{Field, Group};
///
/// let entry_fields = [Field::new("PartyID", 448, "idString")];
/// let parties = Group::new("Parties", 10)
///     .with_block_length(8)
///     .with_fields(&entry_fields);
/// assert_eq!(parties.fields.len(), 1);
/// assert_eq!(parties.block_length, 8);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group<'a> {
    /// Group name, unique within its parent.
    pub name: &'a str,

    /// FIX field tag (or a local id), unique within its parent.
    pub id: u16,

    /// The name of the group-dimension encoding.
    pub dimension_type: &'a str,

    /// Fixed length of one entry, excluding nested groups and data.
    pub block_length: u16,

    /// The FIX semantic type, if any.
    pub semantic_type: Option<&'a str>,

    /// The entry's fixed-length fields.
    pub fields: &'a [Field<'a>],

    /// The entry's nested repeating groups.
    pub groups: &'a [Group<'a>],

    /// The entry's variable-length data fields.
    pub data: &'a [Data<'a>],

    /// Schema version in which this group first appeared.
    pub since_version: u32,

    /// Schema version in which this group was deprecated, if any.
    pub deprecated: Option<u32>,

    /// Free-form documentation from the schema.
    pub description: Option<&'a str>,
}

impl<'a> Group<'a> {
    /// Create an empty group with the default `groupSizeEncoding` dimension
    /// encoding and a zero entry length.
    pub fn new(name: &'a str, id: u16) -> Self {
        Self {
            name,
            id,
            dimension_type: "groupSizeEncoding",
            block_length: 0,
            semantic_type: None,
            fields: &[],
            groups: &[],
            data: &[],
            since_version: 0,
            deprecated: None,
            description: None,
        }
    }

    /// Set the name of the group-dimension encoding.
    #[must_use]
    pub fn with_dimension_type(mut self, dimension_type: &'a str) -> Self {
        self.dimension_type = dimension_type;
        self
    }

    /// Set the fixed length of one entry, excluding nested groups and data.
    #[must_use]
    pub fn with_block_length(mut self, block_length: u16) -> Self {
        self.block_length = block_length;
        self
    }

    /// Set the entry's fixed-length fields.
    #[must_use]
    pub fn with_fields(mut self, fields: &'a [Field<'a>]) -> Self {
        self.fields = fields;
        self
    }

    /// Set the entry's nested repeating groups.
    #[must_use]
    pub fn with_groups(mut self, groups: &'a [Group<'a>]) -> Self {
        self.groups = groups;
        self
    }

    /// Set the entry's variable-length data fields.
    #[must_use]
    pub fn with_data(mut self, data: &'a [Data<'a>]) -> Self {
        self.data = data;
        self
    }

    /// Set the FIX semantic type.
    #[must_use]
    pub fn with_semantic_type(mut self, semantic_type: &'a str) -> Self {
        self.semantic_type = Some(semantic_type);
        self
    }

    /// Set the schema version in which this group first appeared.
    #[must_use]
    pub fn with_since_version(mut self, since_version: u32) -> Self {
        self.since_version = since_version;
        self
    }

    /// Set the schema version in which this group was deprecated.
    #[must_use]
    pub fn with_deprecated(mut self, deprecated: u32) -> Self {
        self.deprecated = Some(deprecated);
        self
    }

    /// Set the free-form documentation.
    #[must_use]
    pub fn with_description(mut self, description: &'a str) -> Self {
        self.description = Some(description);
        self
    }
}

/// A `<message>` template.
///
/// The fixed-length fields form the root block, `block_length` octets long,
/// excluding the message header. They are followed, in order, by the message's
/// repeating groups and then its variable-length data fields.
///
/// # Examples
///
/// A message needs a name and a template id; the fixed `block_length` is set
/// with [`Self::with_block_length`]:
///
/// ```
/// use serde_sbe::sbe::{Field, Message};
///
/// let fields = [Field::new("SeqNum", 34, "uint32")];
/// let heartbeat = Message::new("Heartbeat", 1)
///     .with_block_length(4)
///     .with_fields(&fields);
/// assert_eq!(heartbeat.block_length, 4);
/// assert_eq!(heartbeat.fields.len(), 1);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message<'a> {
    /// Message name, unique among messages in the schema.
    pub name: &'a str,
    /// Template id carried in the message header.
    pub id: u16,
    /// Fixed length of the root block, excluding header, groups and data.
    pub block_length: u16,
    /// The FIX semantic type, if any.
    pub semantic_type: Option<&'a str>,
    /// The root block's fixed-length fields.
    pub fields: &'a [Field<'a>],
    /// The message's repeating groups.
    pub groups: &'a [Group<'a>],
    /// The message's variable-length data fields.
    pub data: &'a [Data<'a>],
    /// Schema version in which this message first appeared.
    pub since_version: u32,
    /// Schema version in which this message was deprecated, if any.
    pub deprecated: Option<u32>,
    /// Free-form documentation from the schema.
    pub description: Option<&'a str>,
}

impl<'a> Message<'a> {
    /// Create an empty message, leaving `block_length` at `0`.
    ///
    /// Set [`block_length`](Self::block_length) explicitly with
    /// [`Self::with_block_length`].
    pub fn new(name: &'a str, id: u16) -> Self {
        Self {
            name,
            id,
            block_length: 0,
            semantic_type: None,
            fields: &[],
            groups: &[],
            data: &[],
            since_version: 0,
            deprecated: None,
            description: None,
        }
    }

    /// Set the fixed length of the root block, excluding header, groups and
    /// data.
    #[must_use]
    pub fn with_block_length(mut self, block_length: u16) -> Self {
        self.block_length = block_length;
        self
    }

    /// Set the root block's fixed-length fields.
    #[must_use]
    pub fn with_fields(mut self, fields: &'a [Field<'a>]) -> Self {
        self.fields = fields;
        self
    }

    /// Set the message's repeating groups.
    #[must_use]
    pub fn with_groups(mut self, groups: &'a [Group<'a>]) -> Self {
        self.groups = groups;
        self
    }

    /// Set the message's variable-length data fields.
    #[must_use]
    pub fn with_data(mut self, data: &'a [Data<'a>]) -> Self {
        self.data = data;
        self
    }

    /// Set the FIX semantic type.
    #[must_use]
    pub fn with_semantic_type(mut self, semantic_type: &'a str) -> Self {
        self.semantic_type = Some(semantic_type);
        self
    }

    /// Set the schema version in which this message first appeared.
    #[must_use]
    pub fn with_since_version(mut self, since_version: u32) -> Self {
        self.since_version = since_version;
        self
    }

    /// Set the schema version in which this message was deprecated.
    #[must_use]
    pub fn with_deprecated(mut self, deprecated: u32) -> Self {
        self.deprecated = Some(deprecated);
        self
    }

    /// Set the free-form documentation.
    #[must_use]
    pub fn with_description(mut self, description: &'a str) -> Self {
        self.description = Some(description);
        self
    }
}


#[cfg(test)]
mod test {
    use super::*;

    // ---------------------------------------------------------------
    //  Defaults
    // ---------------------------------------------------------------

    #[test]
    fn should_default_byte_order_to_little_endian() {
        assert_eq!(ByteOrder::default(), ByteOrder::LittleEndian);
    }

    #[test]
    fn should_default_presence_to_required() {
        assert_eq!(Presence::default(), Presence::Required);
    }

    // ---------------------------------------------------------------
    //  Simple encodings
    // ---------------------------------------------------------------

    #[test]
    fn should_default_simple_type_to_required() {
        let ty = SimpleType::new("qty", PrimitiveType::UInt32);
        assert_eq!(ty.length, 1);
        assert_eq!(ty.presence, Presence::Required);
        assert_eq!(ty.offset, None);
        assert_eq!(ty.value_ref, None);
        assert_eq!(ty.since_version, 0);
        assert_eq!(ty.deprecated, None);
        assert_eq!(ty.constant, None);
    }

    // ---------------------------------------------------------------
    //  The encoding tree
    // ---------------------------------------------------------------

    #[test]
    fn should_keep_composite_members_in_schema_order() {
        let members = [
            CompositeMember::Type(SimpleType::new("blockLength", PrimitiveType::UInt16)),
            CompositeMember::Type(SimpleType::new("templateId", PrimitiveType::UInt16)),
            CompositeMember::Type(SimpleType::new("schemaId", PrimitiveType::UInt16)),
            CompositeMember::Type(SimpleType::new("version", PrimitiveType::UInt16)),
        ];
        let composite = CompositeType::new("messageHeader").with_members(&members);

        assert!(
            composite
                .members
                .iter()
                .map(|member| match member {
                    CompositeMember::Type(t) => t.name,
                    CompositeMember::Enum(e) => e.name,
                    CompositeMember::Set(s) => s.name,
                    CompositeMember::Composite(c) => c.name,
                    CompositeMember::Ref(r) => r.name,
                })
                .eq(["blockLength", "templateId", "schemaId", "version"])
        );
    }

    // ---------------------------------------------------------------
    //  The message tree
    // ---------------------------------------------------------------

    #[test]
    fn should_default_message_and_group_collections_to_empty() {
        let msg = Message::new("Heartbeat", 1);
        assert!(msg.fields.is_empty());
        assert!(msg.groups.is_empty());
        assert!(msg.data.is_empty());
        assert_eq!(msg.block_length, 0);

        let grp = Group::new("FillsGrp", 1362);
        assert!(grp.fields.is_empty());
        assert!(grp.groups.is_empty());
        assert!(grp.data.is_empty());
        assert_eq!(grp.block_length, 0);
        assert_eq!(grp.dimension_type, "groupSizeEncoding");
    }

    #[test]
    fn should_preserve_nested_groups_and_trailing_data() {
        let inner_fields = [Field::new("PartyID", 448, "idString")];
        let inner = Group::new("MDIncSubGrp", 270)
            .with_block_length(9)
            .with_fields(&inner_fields);

        let entry_fields = [Field::new("MDEntryPx", 271, "optionalDecimal")];
        let entry_groups = [inner];
        let entry_data = [Data::new("Text", 58, "varStringEncoding")];
        let entry = Group::new("MDIncGrp", 268)
            .with_block_length(22)
            .with_fields(&entry_fields)
            .with_groups(&entry_groups)
            .with_data(&entry_data);

        let msg_groups = [entry];
        let msg = Message::new("MarketDataIncrementalRefresh", 35)
            .with_block_length(17)
            .with_groups(&msg_groups);

        assert_eq!(msg.groups.len(), 1);
        let group = &msg.groups[0];
        assert_eq!(group.fields.len(), 1);
        assert_eq!(group.groups.len(), 1);
        assert_eq!(group.groups[0].name, "MDIncSubGrp");
        assert_eq!(group.data.len(), 1);
        assert_eq!(group.data[0].name, "Text");
    }

    // ---------------------------------------------------------------
    //  The schema root
    // ---------------------------------------------------------------

    #[test]
    fn should_default_schema_header_type() {
        let schema = MessageSchema::new(1, 0);
        assert_eq!(schema.id, 1);
        assert_eq!(schema.version, 0);
        assert_eq!(schema.byte_order, ByteOrder::LittleEndian);
        assert_eq!(schema.header_type, "messageHeader");
        assert!(schema.types.is_empty());
        assert!(schema.messages.is_empty());
    }

    #[test]
    fn should_build_an_explicit_message_header() {
        let header_members = [
            CompositeMember::Type(SimpleType::new("blockLength", PrimitiveType::UInt16)),
            CompositeMember::Type(SimpleType::new("templateId", PrimitiveType::UInt16)),
            CompositeMember::Type(SimpleType::new("schemaId", PrimitiveType::UInt16)),
            CompositeMember::Type(SimpleType::new("version", PrimitiveType::UInt16)),
        ];
        let header = Encoding::Composite(
            CompositeType::new("messageHeader").with_members(&header_members),
        );

        let expected = ["blockLength", "templateId", "schemaId", "version"];
        match &header {
            Encoding::Composite(composite) => {
                assert_eq!(composite.name, "messageHeader");
                assert_eq!(composite.members.len(), expected.len());
                for (member, expected) in composite.members.iter().zip(expected) {
                    match member {
                        CompositeMember::Type(simple) => {
                            assert_eq!(simple.name, expected);
                            assert_eq!(simple.primitive_type, PrimitiveType::UInt16);
                            assert_eq!(simple.length, 1);
                            assert_eq!(simple.presence, Presence::Required);
                        }
                        other => panic!("expected a simple type member, got {other:?}"),
                    }
                }
            }
            other => panic!("expected a composite header, got {other:?}"),
        }
    }

    #[test]
    fn should_build_a_trivial_heartbeat_schema() {
        // The smallest useful finance message: the standard four-`uint16`
        // header plus a single uint32 sequence number.
        let header_members = [
            CompositeMember::Type(SimpleType::new("blockLength", PrimitiveType::UInt16)),
            CompositeMember::Type(SimpleType::new("templateId", PrimitiveType::UInt16)),
            CompositeMember::Type(SimpleType::new("schemaId", PrimitiveType::UInt16)),
            CompositeMember::Type(SimpleType::new("version", PrimitiveType::UInt16)),
        ];
        let types = [Encoding::Composite(
            CompositeType::new("messageHeader").with_members(&header_members),
        )];

        let heartbeat_fields = [Field::new("SeqNum", 34, "uint32")];
        let messages = [Message::new("Heartbeat", 1)
            .with_block_length(4)
            .with_fields(&heartbeat_fields)];

        let schema = MessageSchema::new(1, 0)
            .with_types(&types)
            .with_messages(&messages);

        let hb = &schema.messages[0];
        assert_eq!(hb.block_length, 4);
        assert_eq!(hb.fields.len(), 1);
        assert_eq!(hb.fields[0].id, 34);
        assert_eq!(hb.fields[0].type_name, "uint32");
        assert_eq!(hb.fields[0].presence, Presence::Required);

        match &schema.types[0] {
            Encoding::Composite(composite) => assert_eq!(composite.members.len(), 4),
            other => panic!("expected a composite header, got {other:?}"),
        }
    }

    #[test]
    fn should_build_a_schema_with_fluent_builders() {
        // Leaf encodings: each setter is chained onto `new`, which only takes
        // the mandatory attributes.
        let values = [ValidValue::new("Buy", 1)
            .with_description("buy side")
            .with_since_version(1)
            .with_deprecated(2)];
        let side = EnumType::new("Side", EncodingType::Primitive(PrimitiveType::UInt8))
            .with_valid_values(&values)
            .with_semantic_type("Side")
            .with_since_version(1)
            .with_deprecated(2)
            .with_description("order side");
        let choices = [Choice::new("Urgent", 0)
            .with_description("urgent delivery")
            .with_since_version(1)
            .with_deprecated(2)];
        let flags = SetType::new("Flags", EncodingType::Primitive(PrimitiveType::UInt8))
            .with_choices(&choices)
            .with_offset(1)
            .with_semantic_type("Flags")
            .with_since_version(1)
            .with_deprecated(2)
            .with_description("order flags");
        let symbol = SimpleType::new("Symbol", PrimitiveType::Char)
            .with_length(8)
            .with_offset(0)
            .with_character_encoding("ASCII");
        let message_type = SimpleType::new("MsgType", PrimitiveType::Char)
            .with_presence(Presence::Constant)
            .with_constant("D");
        let qty = SimpleType::new("Qty", PrimitiveType::UInt32)
            .with_length(2)
            .with_presence(Presence::Optional)
            .with_value_ref("Side.Buy")
            .with_semantic_type("Qty")
            .with_min_value(0)
            .with_max_value(1_000)
            .with_null_value(0)
            .with_since_version(1)
            .with_deprecated(2)
            .with_description("quantity");
        let reference = RefType::new("SymbolRef", "Symbol")
            .with_offset(4)
            .with_since_version(1)
            .with_deprecated(2);
        let pair_members = [
            CompositeMember::Type(symbol),
            CompositeMember::Ref(reference),
        ];
        let pair = CompositeType::new("Pair")
            .with_members(&pair_members)
            .with_offset(2)
            .with_semantic_type("Pair")
            .with_since_version(1)
            .with_deprecated(2)
            .with_description("a pair");
        let types = [
            Encoding::Composite(pair),
            Encoding::Enum(side),
            Encoding::Set(flags),
            Encoding::Simple(message_type),
            Encoding::Simple(qty),
        ];

        // A message with a root block, a variable-length field and a nested
        // repeating group.
        let fields = [Field::new("Price", 44, "Qty")
            .with_presence(Presence::Optional)
            .with_offset(4)
            .with_value_ref("Side.Buy")
            .with_epoch("unix")
            .with_time_unit("nanosecond")
            .with_semantic_type("Price")
            .with_since_version(1)
            .with_deprecated(2)
            .with_description("limit price")];
        let data = [Data::new("Text", 58, "varString")
            .with_semantic_type("Text")
            .with_since_version(1)
            .with_deprecated(2)
            .with_description("free text")];
        let nested_fields = [Field::new("PartyID", 448, "Symbol")];
        let nested = [Group::new("Party", 10)
            .with_dimension_type("groupSizeEncoding")
            .with_block_length(8)
            .with_fields(&nested_fields)
            .with_semantic_type("Party")
            .with_since_version(1)
            .with_deprecated(2)
            .with_description("party detail")];
        let groups = [Group::new("Fills", 11)
            .with_block_length(12)
            .with_fields(&fields)
            .with_groups(&nested)
            .with_data(&data)
            .with_deprecated(2)];
        let message = Message::new("NewOrder", 14)
            .with_block_length(12)
            .with_fields(&fields)
            .with_groups(&groups)
            .with_data(&data)
            .with_semantic_type("NewOrder")
            .with_since_version(1)
            .with_deprecated(2)
            .with_description("a new order");
        let messages = [message];

        let schema = MessageSchema::new(7, 3)
            .with_byte_order(ByteOrder::BigEndian)
            .with_header_type("messageHeader")
            .with_types(&types)
            .with_messages(&messages)
            .with_package("example")
            .with_semantic_version("7.3")
            .with_description("builder demo");

        assert_eq!(schema.id, 7);
        assert_eq!(schema.version, 3);
        assert_eq!(schema.byte_order, ByteOrder::BigEndian);
        assert_eq!(schema.package, Some("example"));
        assert_eq!(schema.semantic_version, Some("7.3"));
        assert_eq!(schema.description, Some("builder demo"));
        assert_eq!(schema.types.len(), 5);
        assert_eq!(schema.messages.len(), 1);

        let msg = &schema.messages[0];
        assert_eq!(msg.block_length, 12);
        assert_eq!(msg.fields[0].offset, Some(4));
        assert_eq!(msg.fields[0].epoch, Some("unix"));
        assert_eq!(msg.data[0].since_version, 1);
        assert_eq!(msg.groups[0].block_length, 12);
        assert_eq!(msg.groups[0].groups[0].name, "Party");

        match &schema.types[0] {
            Encoding::Composite(composite) => {
                assert_eq!(composite.offset, Some(2));
                assert_eq!(composite.members.len(), 2);
            }
            other => panic!("expected the Pair composite, got {other:?}"),
        }
    }
}


// ---------------

pub trait Serialize {
    fn header_message(&self) -> Encoding;
}