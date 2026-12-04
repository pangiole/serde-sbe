//! Name resolution over the dumb [`sbe::MessageSchema`] model.
//!
//! [`crate::sbe`] is a pure, zero-copy mirror of the SBE 1.0 XSD: it stores every
//! encoding and message template by name and never resolves a reference. This
//! module adds the thin, read-only "view" layer on top, so the encoder and
//! serializer can ask for an encoding or template by name instead of walking the
//! catalogue themselves.
//!
//! The view *borrows* the schema (it owns no data), so it costs nothing, works
//! without `alloc`, and leaves [`crate::sbe`] a plain data model.

use crate::internal::error::SbeError;
use crate::internal::result::SbeResult;
use crate::sbe;


/// A read-only view over a [`sbe::MessageSchema`].
///
/// The wrapped schema stays a dumb data model; this type answers what the codec
/// actually asks of it: where the encoding or template called `X` is, and the
/// scalar facts the wire layout needs (schema id, version and byte order). It
/// holds a shared reference to the schema and is [`Copy`], so callers can build
/// one on demand for free.
#[derive(Clone, Copy)]
pub struct SchemaView<'a> {
    // The dumb schema model, borrowed rather than copied.
    schema: &'a sbe::MessageSchema<'a>,
}


impl<'a> SchemaView<'a> {
    /// Create a view over the given schema.
    pub fn new(schema: &'a sbe::MessageSchema<'a>) -> Self {
        Self { schema }
    }

    /// The schema identifier, carried as `schemaId` in every message header.
    pub fn id(&self) -> u16 {
        self.schema.id
    }

    /// The schema version, carried as `version` in every message header.
    pub fn version(&self) -> u32 {
        self.schema.version
    }

    /// The byte order every multibyte encoding follows.
    pub fn byte_order(&self) -> sbe::ByteOrder {
        self.schema.byte_order
    }

    /// The message template declared under `name`.
    ///
    /// # Errors
    ///
    /// Returns [`SbeError::UndefinedMessage`] when no message template matches
    /// `name`.
    pub fn message(&self, name: &'static str) -> SbeResult<&'a sbe::Message<'a>> {
        self.schema
            .messages
            .iter()
            .find(|message| message.name == name)
            .ok_or(SbeError::UndefinedMessage(name))
    }

    /// The message-header composite named by [`sbe::MessageSchema::header_type`].
    ///
    /// # Errors
    ///
    /// Returns [`SbeError::UndefinedHeader`] when no composite under
    /// [`sbe::MessageSchema::types`] matches `header_type`.
    pub fn header_composite(&self) -> SbeResult<&'a sbe::CompositeType<'a>> {
        self.schema
            .types
            .iter()
            .find_map(|encoding| match encoding {
                sbe::Encoding::Composite(composite) if composite.name == self.schema.header_type => {
                    Some(composite)
                }
                _ => None,
            })
            .ok_or(SbeError::UndefinedHeader)
    }

    /// Validate the given message-header member, reporting only whether it can be
    /// encoded.
    ///
    /// This is the full check used by the encoder's validation pass: the member
    /// must be a single inline scalar with a known header name, an unsigned
    /// integer type, and a value that fits the declared width. It returns `()`
    /// on success so a caller that only needs a yes/no answer does not carry the
    /// resolved pair around.
    pub fn validate_header_member(&self, message: &sbe::Message, member: &sbe::CompositeMember) -> SbeResult<()> {
        self.resolve_header_member(message, member).map(|_| ())
    }


    /// Resolve the given message header member to the primitive type and value it
    /// encodes, or report why it cannot be part of the message header.
    ///
    /// The header is a run of inline scalar members whose names map to known
    /// values, so a nested composite, an enum/set, a `<ref>`, or a fixed array
    /// cannot supply a single header value and is rejected.
    ///
    /// The SBE 1.0 standard requires every header field to be an unsigned
    /// integer type ("each of these fields must be encoded as an unsigned
    /// integer type", `03MessageStructure.md`), so a `char`, `float`, `double`
    /// or *signed* member is rejected with [`SbeError::UnsupportedMember`].
    /// The value carried by any of the six standard members (`blockLength`,
    /// `templateId`, `schemaId`, `version`, `numGroups`, `numVarDataFields`)
    /// must also fit the declared unsigned width; a value that would otherwise
    /// be silently truncated is rejected with [`SbeError::ValueOutOfRange`].
    pub fn resolve_header_member(&self, message: &sbe::Message, member: &sbe::CompositeMember) -> SbeResult<(sbe::PrimitiveType, u64)> {
        let (primitive, value) = self.header_member_value(message, member)?;

        // A header field must be an unsigned integer: the standard reserves
        // `char`, `float` and `double`, and requires "each of these fields [to]
        // be encoded as an unsigned integer type" (`03MessageStructure.md`,
        // "Message header schema"), so a signed declaration is rejected as
        // non-conformant.
        if !matches!(
            primitive,
            sbe::PrimitiveType::UInt8
                | sbe::PrimitiveType::UInt16
                | sbe::PrimitiveType::UInt32
                | sbe::PrimitiveType::UInt64
        ) {
            return Err(SbeError::unsupported_member(member.name()));
        }

        // Reject a value that does not fit the declared unsigned width rather
        // than letting the encoder truncate it silently.
        if !value_fits(primitive, value) {
            return Err(SbeError::ValueOutOfRange { value, primitive });
        }

        Ok((primitive, value))
    }



    /// The primitive type and wire value a header member carries, *without* the
    /// unsigned-type and range validation done by [`SchemaView::resolve_header_member`].
    ///
    /// This is the reduced lookup the encoder's second pass uses after
    /// [`SchemaView::validate_header_member`] has accepted every member: it only re-derives
    /// `(primitive, value)` from the member name, which no fixed-size buffer could cache in
    /// no_std environments because the header member count is unbounded.
    pub(crate) fn header_member_value(&self, message: &sbe::Message, member: &sbe::CompositeMember) -> SbeResult<(sbe::PrimitiveType, u64)> {
        // Destructure the member to a simple type
        let sbe::CompositeMember::Type(simple) = member else {
            return Err(SbeError::unsupported_member(member.name()));
        };
        // A message header field is a single scalar, never an array.
        if simple.length != 1 {
            return Err(SbeError::unsupported_member(simple.name));
        }

        // The value is chosen by name, so the declared order is free to differ
        // from the conventional blockLength-first layout. The four identity
        // fields come from the message template and the schema; the two
        // extension counters count the message's *root-level* groups and data
        // fields — a nested group lives inside a `Group` and a nested data field
        // inside a `Group`, so neither appears in this message's own slices. The
        // value is resolved as the widest unsigned integer so the range check in
        // `resolve_header_member` sees its true magnitude.
        let value = match simple.name {
            "blockLength"      => u64::from(message.block_length),
            "templateId"       => u64::from(message.id),
            "schemaId"         => u64::from(self.id()),
            "version"          => u64::from(self.version()),
            "numGroups"        => message.groups.len() as u64,
            "numVarDataFields" => message.data.len() as u64,
            _                  => return Err(SbeError::unsupported_member(simple.name)),
        };

        Ok((simple.primitive_type, value))
    }
}


/// Whether `value` fits the maximum of the unsigned `primitive` width.
///
/// Only the unsigned integer primitives reach this point
/// ([`SchemaView::resolve_header_member`] rejects every other type first), so the
/// check is a plain upper bound.
fn value_fits(primitive: sbe::PrimitiveType, value: u64) -> bool {
    match primitive {
        sbe::PrimitiveType::UInt8 => value <= u64::from(u8::MAX),
        sbe::PrimitiveType::UInt16 => value <= u64::from(u16::MAX),
        sbe::PrimitiveType::UInt32 => value <= u64::from(u32::MAX),
        sbe::PrimitiveType::UInt64 => true,
        // Unreachable: `resolve_header_member` admits unsigned members only.
        _ => false,
    }
}


// ======================================================================
//   U  N  I  T     T  E   S  T
// ======================================================================

// The view is only a name index, so these tests assert exactly that: a hit and
// a miss for message templates, the header composite resolved through the
// default and a custom `header_type`, and the two ways resolution fails (no
// matching encoding, and a matching name that is not a composite).
#[cfg(test)]
mod tests {
    use super::SchemaView;
    use crate::internal::error::SbeError;
    use crate::sbe;

    // The conventional four `uint16` members of a `messageHeader` composite.
    const HEADER_MEMBERS: &[sbe::CompositeMember<'static>] = &[
        sbe::CompositeMember::Type(sbe::EncodedDataType::new("blockLength", sbe::PrimitiveType::UInt16)),
        sbe::CompositeMember::Type(sbe::EncodedDataType::new("templateId", sbe::PrimitiveType::UInt16)),
        sbe::CompositeMember::Type(sbe::EncodedDataType::new("schemaId", sbe::PrimitiveType::UInt16)),
        sbe::CompositeMember::Type(sbe::EncodedDataType::new("version", sbe::PrimitiveType::UInt16)),
    ];

    // `CompositeType::new` is not `const`, so build the composite with a struct
    // literal in a `const` item to keep the schema `'static`.
    const MESSAGE_HEADER: sbe::Encoding<'static> = sbe::Encoding::Composite(sbe::CompositeType {
        name: "messageHeader",
        members: HEADER_MEMBERS,
        offset: None,
        semantic_type: None,
        since_version: 0,
        deprecated: None,
        description: None,
    });

    // `Message::new` is not `const`, so spell the template out as a struct literal
    // to keep it `'static` as well.
    const MESSAGES: &[sbe::Message<'static>] = &[sbe::Message {
        name: "Ping",
        id: 1,
        block_length: 0,
        semantic_type: None,
        fields: &[],
        groups: &[],
        data: &[],
        since_version: 0,
        deprecated: None,
        description: None,
    }];

    // A schema declaring the conventional `messageHeader` and a `Ping` template.
    const TYPES: &[sbe::Encoding<'static>] = &[MESSAGE_HEADER];

    fn schema() -> sbe::MessageSchema<'static> {
        sbe::MessageSchema::new(91, 2)
            .with_types(TYPES)
            .with_messages(MESSAGES)
    }

    #[test]
    fn should_find_a_message_template_by_name() {
        let schema = schema();
        let view = SchemaView::new(&schema);

        assert_eq!(view.message("Ping").map(|message| message.id), Ok(1));
        assert!(matches!(
            view.message("Pong"),
            Err(SbeError::UndefinedMessage(name)) if name == "Pong"
        ));
    }

    #[test]
    fn should_resolve_the_default_header_composite() {
        let schema = schema();
        let view = SchemaView::new(&schema);

        let header = view.header_composite().unwrap();
        assert_eq!(header.name, "messageHeader");
        assert_eq!(header.members.len(), HEADER_MEMBERS.len());
    }

    #[test]
    fn should_resolve_a_custom_header_type() {
        // The same composite, selected through a non-default `header_type`.
        const CUSTOM: sbe::Encoding<'static> = sbe::Encoding::Composite(sbe::CompositeType {
            name: "msgHeader",
            members: HEADER_MEMBERS,
            offset: None,
            semantic_type: None,
            since_version: 0,
            deprecated: None,
            description: None,
        });
        const TYPES: &[sbe::Encoding<'static>] = &[CUSTOM];

        let schema = sbe::MessageSchema::new(91, 2)
            .with_header_type("msgHeader")
            .with_types(TYPES);
        let view = SchemaView::new(&schema);

        assert_eq!(view.header_composite().unwrap().name, "msgHeader");
    }

    #[test]
    fn should_reject_a_missing_header_composite() {
        // No `<types>` at all, so `header_type` names nothing.
        let schema = sbe::MessageSchema::new(91, 2);
        let view = SchemaView::new(&schema);

        assert!(matches!(
            view.header_composite(),
            Err(SbeError::UndefinedHeader)
        ));
    }

    #[test]
    fn should_reject_a_header_type_that_is_not_a_composite() {
        // An encoding carries the header name, but it is a scalar, not a composite.
        const TYPES: &[sbe::Encoding<'static>] = &[sbe::Encoding::Type(sbe::EncodedDataType::new(
            "messageHeader",
            sbe::PrimitiveType::UInt16,
        ))];

        let schema = sbe::MessageSchema::new(91, 2).with_types(TYPES);
        let view = SchemaView::new(&schema);

        assert!(matches!(
            view.header_composite(),
            Err(SbeError::UndefinedHeader)
        ));
    }

    #[test]
    fn should_resolve_each_standard_header_member() {
        let schema = schema();
        let view = SchemaView::new(&schema);
        let message = &MESSAGES[0];

        // Each of the four conventional members resolves to its declared type
        // and the value it carries on the wire.
        assert_eq!(
            view.resolve_header_member(message, &HEADER_MEMBERS[0]).unwrap(),
            (sbe::PrimitiveType::UInt16, 0), // blockLength
        );
        assert_eq!(
            view.resolve_header_member(message, &HEADER_MEMBERS[1]).unwrap(),
            (sbe::PrimitiveType::UInt16, 1), // templateId
        );
        assert_eq!(
            view.resolve_header_member(message, &HEADER_MEMBERS[2]).unwrap(),
            (sbe::PrimitiveType::UInt16, 91), // schemaId
        );
        assert_eq!(
            view.resolve_header_member(message, &HEADER_MEMBERS[3]).unwrap(),
            (sbe::PrimitiveType::UInt16, 2), // version
        );
    }

    #[test]
    fn should_resolve_the_two_extension_counters() {
        // `numGroups` and `numVarDataFields` count *root-level* repeating groups
        // and data fields. The message here declares one root group — itself
        // carrying a nested group and a data field — plus one root data field, so
        // both counters must read 1, not the nested members on top.
        const COUNTERS: &[sbe::CompositeMember<'static>] = &[
            sbe::CompositeMember::Type(sbe::EncodedDataType::new("numGroups", sbe::PrimitiveType::UInt16)),
            sbe::CompositeMember::Type(sbe::EncodedDataType::new("numVarDataFields", sbe::PrimitiveType::UInt16)),
        ];
        const COUNTER_TYPES: &[sbe::Encoding<'static>] = &[sbe::Encoding::Composite(sbe::CompositeType {
            name: "messageHeader",
            members: COUNTERS,
            offset: None,
            semantic_type: None,
            since_version: 0,
            deprecated: None,
            description: None,
        })];

        let nested = sbe::Group::new("Inner", 3);
        let nested_groups = [nested];
        let group_data = [sbe::Data::new("GroupText", 4, "varData")];
        let groups = [sbe::Group::new("parties", 2)
            .with_groups(&nested_groups)
            .with_data(&group_data)];
        let data = [sbe::Data::new("Text", 5, "varData")];

        let schema = sbe::MessageSchema::new(91, 2).with_types(COUNTER_TYPES);
        let view = SchemaView::new(&schema);
        let message = sbe::Message::new("WithExtensions", 7)
            .with_groups(&groups)
            .with_data(&data);

        assert_eq!(
            view.resolve_header_member(&message, &COUNTERS[0]).unwrap(),
            (sbe::PrimitiveType::UInt16, 1), // numGroups: one root group
        );
        assert_eq!(
            view.resolve_header_member(&message, &COUNTERS[1]).unwrap(),
            (sbe::PrimitiveType::UInt16, 1), // numVarDataFields: one root data field
        );
    }

    #[test]
    fn should_validate_each_standard_header_member() {
        let schema = schema();
        let view = SchemaView::new(&schema);
        let message = &MESSAGES[0];

        // Validation discards the value, so it only reports success.
        for member in HEADER_MEMBERS {
            assert_eq!(view.validate_header_member(message, member), Ok(()));
        }
    }

    #[test]
    fn should_report_a_header_member_that_cannot_be_validated() {
        // `validate_header_member` is the full check, so it rejects a signed
        // declaration just like `resolve_header_member` does.
        const SIGNED: &[sbe::CompositeMember<'static>] = &[sbe::CompositeMember::Type(
            sbe::EncodedDataType::new("blockLength", sbe::PrimitiveType::Int16),
        )];
        let schema = schema();
        let view = SchemaView::new(&schema);

        assert_eq!(
            view.validate_header_member(&MESSAGES[0], &SIGNED[0]),
            Err(SbeError::unsupported_member("blockLength"))
        );
    }

    #[test]
    fn should_read_a_header_value_without_revalidating() {
        // `header_member_value` is the reduced lookup used after validation: it
        // re-derives the value but does *not* apply the type or range checks, so a
        // value `resolve_header_member` would reject as out of range is still read.
        const NARROW: &[sbe::CompositeMember<'static>] = &[sbe::CompositeMember::Type(
            sbe::EncodedDataType::new("blockLength", sbe::PrimitiveType::UInt8),
        )];
        let schema = schema();
        let view = SchemaView::new(&schema);
        let message = sbe::Message::new("Big", 1).with_block_length(300);

        assert_eq!(
            view.header_member_value(&message, &NARROW[0]),
            Ok((sbe::PrimitiveType::UInt8, 300)),
        );
    }

    #[test]
    fn should_reject_a_non_scalar_header_value() {
        // A fixed array cannot supply a single header value, so even the reduced
        // lookup refuses it.
        let schema = schema();
        let view = SchemaView::new(&schema);
        let member = sbe::CompositeMember::Type(
            sbe::EncodedDataType::new("blockLength", sbe::PrimitiveType::UInt16).with_length(2),
        );

        assert_eq!(
            view.header_member_value(&MESSAGES[0], &member),
            Err(SbeError::unsupported_member("blockLength"))
        );
    }

    #[test]
    fn should_reject_a_referenced_header_value() {
        // A `<ref>` is not an inline scalar, so it cannot be a header member.
        let schema = schema();
        let view = SchemaView::new(&schema);
        let member =
            sbe::CompositeMember::Ref(sbe::RefType::new("blockLength", "someType"));

        assert_eq!(
            view.header_member_value(&MESSAGES[0], &member),
            Err(SbeError::unsupported_member("blockLength"))
        );
    }

    #[test]
    fn should_reject_a_header_member_with_an_unknown_name() {
        const UNKNOWN: &[sbe::CompositeMember<'static>] = &[sbe::CompositeMember::Type(
            sbe::EncodedDataType::new("mysteryField", sbe::PrimitiveType::UInt16),
        )];
        let schema = schema();
        let view = SchemaView::new(&schema);

        assert_eq!(
            view.resolve_header_member(&MESSAGES[0], &UNKNOWN[0]),
            Err(SbeError::unsupported_member("mysteryField"))
        );
    }

    #[test]
    fn should_reject_a_signed_header_member() {
        // The standard requires header fields to be unsigned integer types, so
        // a signed declaration is rejected even though it is a plain integer.
        const SIGNED: &[sbe::CompositeMember<'static>] = &[sbe::CompositeMember::Type(
            sbe::EncodedDataType::new("blockLength", sbe::PrimitiveType::Int16),
        )];
        const SIGNED_TYPES: &[sbe::Encoding<'static>] = &[sbe::Encoding::Composite(sbe::CompositeType {
            name: "messageHeader",
            members: SIGNED,
            offset: None,
            semantic_type: None,
            since_version: 0,
            deprecated: None,
            description: None,
        })];
        let schema = sbe::MessageSchema::new(91, 2).with_types(SIGNED_TYPES);
        let view = SchemaView::new(&schema);
        let message = sbe::Message::new("Ping", 1);

        assert_eq!(
            view.resolve_header_member(&message, &SIGNED[0]),
            Err(SbeError::unsupported_member("blockLength"))
        );
    }

    #[test]
    fn should_reject_a_block_length_too_wide_for_its_unsigned_type() {
        // A uint8 `blockLength` cannot hold a block of 300 octets; the value is
        // rejected rather than silently truncated to 44.
        const NARROW: &[sbe::CompositeMember<'static>] = &[sbe::CompositeMember::Type(
            sbe::EncodedDataType::new("blockLength", sbe::PrimitiveType::UInt8),
        )];
        const NARROW_TYPES: &[sbe::Encoding<'static>] = &[sbe::Encoding::Composite(sbe::CompositeType {
            name: "messageHeader",
            members: NARROW,
            offset: None,
            semantic_type: None,
            since_version: 0,
            deprecated: None,
            description: None,
        })];
        let schema = sbe::MessageSchema::new(91, 2).with_types(NARROW_TYPES);
        let view = SchemaView::new(&schema);
        let message = sbe::Message::new("Big", 1).with_block_length(300);

        assert_eq!(
            view.resolve_header_member(&message, &NARROW[0]),
            Err(SbeError::ValueOutOfRange {
                value: 300,
                primitive: sbe::PrimitiveType::UInt8,
            })
        );
    }

    #[test]
    fn should_reject_a_schema_version_too_wide_for_its_unsigned_type() {
        // A uint16 `version` cannot hold schema version 70000.
        const NARROW: &[sbe::CompositeMember<'static>] = &[sbe::CompositeMember::Type(
            sbe::EncodedDataType::new("version", sbe::PrimitiveType::UInt16),
        )];
        const NARROW_TYPES: &[sbe::Encoding<'static>] = &[sbe::Encoding::Composite(sbe::CompositeType {
            name: "messageHeader",
            members: NARROW,
            offset: None,
            semantic_type: None,
            since_version: 0,
            deprecated: None,
            description: None,
        })];
        let schema = sbe::MessageSchema::new(91, 70_000).with_types(NARROW_TYPES);
        let view = SchemaView::new(&schema);
        let message = sbe::Message::new("Ping", 1);

        assert_eq!(
            view.resolve_header_member(&message, &NARROW[0]),
            Err(SbeError::ValueOutOfRange {
                value: 70_000,
                primitive: sbe::PrimitiveType::UInt16,
            })
        );
    }
}
