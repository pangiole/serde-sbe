use serde_sbe::sbe;

//
// <?xml version="1.0" encoding="UTF-8"?>
// <sbe:messageSchema xmlns:sbe="http://fixprotocol.io"
//                    id="102" version="0" semanticVersion="1.0"
//                    headerType="customMessageHeader"
//                    byteOrder="bigEndian">
//     <types>
//       <composite name="customMessageHeader">
//           <type name="schemaId"    primitiveType="uint8"/>
//           <type name="version"     primitiveType="uint8"/>
//           <type name="templateId"  primitiveType="uint8"/>
//           <type name="blockLength" primitiveType="uint8"/>
//       </composite>
//       <type name="SequenceNumber" primitiveType="uint32" />
//     </types>
//
//     <message name="Ping" id="1" blockLength="0" />
//
//     <message name="Heartbeat" id="2" blockLength="6" description="Session heartbeat with sequence tracking">
//       <field name="seqNum" id="1" type="SequenceNumber"/>
//     </message>
//
// </sbe:messageSchema>
//

// -------------------------------------------------------------
//   A P P L I C A T I O N     M O D E L
// -------------------------------------------------------------

#[derive(serde::Serialize)]
struct SequenceNumber(u32);

#[derive(serde::Serialize)]
struct Heartbeat {
    seq_num: SequenceNumber
}


// -------------------------------------------------------------
//   I N T E G R A T I O N   T E S T
// -------------------------------------------------------------

#[ignore]
#[test]
fn should_build_schema_and_serialize_message() {

    let message_header_name = "customMessageHeader";

    let header_members = [
        sbe::CompositeMember::Type(sbe::EncodedDataType::new("schemaId", sbe::PrimitiveType::UInt8)),
        sbe::CompositeMember::Type(sbe::EncodedDataType::new("templateId", sbe::PrimitiveType::UInt8)),
        sbe::CompositeMember::Type(sbe::EncodedDataType::new("blockLength", sbe::PrimitiveType::UInt8)),
    ];

    let message_header_tye = sbe::Encoding::Composite(
        sbe::CompositeType::new(message_header_name).with_members(&header_members)
    );

    let sequence_number_type = sbe::Encoding::Type(
        sbe::EncodedDataType::new("sequenceNumber", sbe::PrimitiveType::UInt32) // 4 bytes
    );

    let types = [
        message_header_tye,
        sequence_number_type
    ];

    let fields = [
        sbe::Field::new("seqNum", 1, "sequenceNumber")
    ];

    // The root block is eight octets: a lone `uint64`.
    let messages = [
        sbe::Message::new("Ping", 1),
        sbe::Message::new("Heartbeat", 2)
            .with_block_length(4 + 2) // 2 bytes more than necessary
            .with_fields(&fields)
            .with_description("Session heartbeat with sequence tracking")
    ];

    // Assemble the complete schema from the shared catalogue and the message
    // template, borrowing only the locals above.
    let schema = sbe::MessageSchema::new(102, 9)
        .with_semantic_version("1.9")
        .with_header_type("customMessageHeader")
        .with_byte_order(sbe::ByteOrder::BigEndian)
        .with_types(&types)
        .with_messages(&messages)
        ;

    // the serializable value
    let value = Heartbeat {
        seq_num: SequenceNumber(42949434)
    };

    // the sink (as stack-allocated array)
    let mut buf = [0u8; 10];

    // exercise the function under test
    let written = serde_sbe::to_slice(&value, &schema, &mut buf).unwrap();

    // make assertions against the contents of the sink
    assert_eq!(written, 8, "to_slice must report the octets it wrote");
    assert_eq!(buf, [
    // header --------------------------------------------
        0x66,                                 // schemaId     102
        0x09,                                 // version      9
        0x02,                                 // templateId   2 = SequenceNumber
        0x04,                                 // blockLength  4
    // body --------------------------------------------
        0x00, 0x00, 0x02, 0x8f, 0x5b, 0x3a    // seq_num       4294967285 (padded)
    ]);
}

