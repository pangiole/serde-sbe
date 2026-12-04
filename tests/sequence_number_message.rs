use serde_sbe::sbe::*;

// ----------------------------------------------------------------
//   X M L   doc  defining  the  SBE  message  schema
// ----------------------------------------------------------------
//
// <?xml version="1.0" encoding="UTF-8"?>
// <sbe:messageSchema xmlns:sbe="http://fixprotocol.io"
//                    id="1" version="0" semanticVersion="1.0"
//                    package="example.heartbeat" headerType="messageHeader"
//                    byteOrder="littleEndian">
//     <types>
//       <composite name="messageHeader">
//           <type name="blockLength" primitiveType="uint16"/>
//           <type name="templateId"  primitiveType="uint16"/>
//           <type name="schemaId"    primitiveType="uint16"/>
//           <type name="version"     primitiveType="uint16"/>
//       </composite>
//       <type name="SequenceNumber" primitiveType="uint64" />
//     </types>
//
//     <message name="Heartbeat" id="1" blockLength="8">
//       <field name="seqNum" id="1" type="SequenceNumber"/>
//     </message>
//
// </sbe:messageSchema>
//

type SequenceNumber = u64;

struct Heartbeat {
    seq_num: SequenceNumber
}

#[ignore]
#[test]
fn should_build_schema_and_serialize_message() {

    let header_members = [
        CompositeMember::Type(SimpleType::new("blockLength", PrimitiveType::UInt16)),
        CompositeMember::Type(SimpleType::new("templateId", PrimitiveType::UInt16)),
        CompositeMember::Type(SimpleType::new("schemaId", PrimitiveType::UInt16)),
        CompositeMember::Type(SimpleType::new("version", PrimitiveType::UInt16))
    ];

    let header = Encoding::Composite(
        CompositeType::new("messageHeader")
            .with_members(&header_members),
    );

    // The other `<types>` entry is a lone `uint64`. `new` takes only the
    // mandatory attributes; every optional attribute is chained with `with_*`.
    let sequence_number = Encoding::Simple(
        SimpleType::new("SequenceNumber", PrimitiveType::UInt64)
    );

    let types = [header, sequence_number];

    // A field that names `SequenceNumber` rather than a primitive, so its type
    // is resolved through the schema's `<types>` catalogue instead of being
    // written inline.
    let fields = [
        Field::new("seqNum", 1, "SequenceNumber")
    ];

    // The root block is eight octets: a lone `uint64`.
    let messages = [
        Message::new("Heartbeat", 1)
            .with_block_length(8)
            .with_fields(&fields)
            .with_description("Session heartbeat with sequence tracking")
    ];

    // Assemble the complete schema from the shared catalogue and the message
    // template, borrowing only the locals above.
    let schema = MessageSchema::new(1, 0)
        .with_types(&types)
        .with_messages(&messages)
        .with_package("example.heartbeat")
        .with_semantic_version("1.0");

    make_assertions_against_example_1(&schema);
}

fn make_assertions_against_example_1(schema: &MessageSchema) {
    assert_eq!(schema.id, 1);
    assert_eq!(schema.version, 0);
    assert_eq!(schema.package, Some("example.heartbeat"));
    assert_eq!(schema.semantic_version, Some("1.0"));
    assert_eq!(schema.description, None);
    assert_eq!(schema.byte_order, ByteOrder::LittleEndian);
    assert_eq!(schema.header_type, "messageHeader");

    let hb = &schema.messages[0];
    assert_eq!(hb.block_length, 8);
    assert_eq!(
        hb.description,
        Some("Session heartbeat with sequence tracking")
    );
    assert_eq!(hb.fields.len(), 1);
    assert_eq!(hb.fields[0].name, "seqNum");
    assert_eq!(hb.fields[0].id, 1);
    assert_eq!(hb.fields[0].type_name, "SequenceNumber");

    // The header is the first `<types>` entry: a composite of four `uint16`s.
    match &schema.types[0] {
        Encoding::Composite(composite) => {
            assert_eq!(composite.name, "messageHeader");
            assert_eq!(composite.members.len(), 4);
        }
        other => panic!("expected a composite header, got {other:?}"),
    }

    // `SequenceNumber` is a fixed eight-octet simple type resolved through the
    // schema's `<types>` rather than a primitive name.
    match &schema.types[1] {
        Encoding::Simple(simple) => {
            assert_eq!(simple.name, "SequenceNumber");
            assert_eq!(simple.primitive_type, PrimitiveType::UInt64);
            assert_eq!(simple.length, 1);
        }
        other => panic!("expected a simple SequenceNumber type, got {other:?}"),
    }
}

