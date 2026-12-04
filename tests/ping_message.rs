use serde_sbe::sbe;

//
// <?xml version="1.0" encoding="UTF-8"?>
// <sbe:messageSchema xmlns:sbe="http://fixprotocol.io"
//                    id="1" version="0"
//                    package="example.ping"
//                    byteOrder="littleEndian">
//
//     <types>
//         <composite name="messageHeader">
//             <type name="blockLength" primitiveType="uint16"/>
//             <type name="templateId"  primitiveType="uint16"/>
//             <type name="schemaId"    primitiveType="uint16"/>
//             <type name="version"     primitiveType="uint16"/>
//         </composite>
//     </types>
//
//     <message name="Ping" id="1" blockLength="0" />
//
// </sbe:messageSchema>
//


// -------------------------------------------------------------
//   A P P L I C A T I O N     M O D E L
// -------------------------------------------------------------

#[derive(serde::Serialize)]
struct Ping;

// impl serde::Serialize for Ping {
//     fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
//     where
//         S: Serializer
//     {
//         serializer.serialize_unit_struct("Ping")
//     }
// }


// -------------------------------------------------------------
//   I N T E G R A T I O N   T E S T
// -------------------------------------------------------------

#[test]
fn should_build_schema_and_serialize_message() {

    let header_members = [
        sbe::CompositeMember::Type(sbe::EncodedDataType::new("blockLength", sbe::PrimitiveType::UInt16)),
        sbe::CompositeMember::Type(sbe::EncodedDataType::new("templateId", sbe::PrimitiveType::UInt16)),
        sbe::CompositeMember::Type(sbe::EncodedDataType::new("schemaId", sbe::PrimitiveType::UInt16)),
        sbe::CompositeMember::Type(sbe::EncodedDataType::new("version", sbe::PrimitiveType::UInt16))
    ];

    let types = [
        sbe::Encoding::Composite(sbe::CompositeType::new("messageHeader").with_members(&header_members))
    ];

    let messages = [
        sbe::Message::new("Ping", 1)
    ];

    let schema = sbe::MessageSchema::new(91, 2)
        //.with_header_type("messageHeader")
        //.with_byte_order(sbe::ByteOrder::LittleEndian)
        .with_package("example.ping")
        .with_types(&types)
        .with_messages(&messages)
        ;

    // the serializable value
    let value = Ping {};

    // the sink (as stack-allocated array)
    let mut buf = [0u8; 8];

    // exercise the function under test
    let written = serde_sbe::to_slice(&value, &schema, &mut buf).unwrap();

    // make assertions against the contents of the sink
    assert_eq!(written, 8, "to_slice must report the octets it wrote");
    assert_eq!(buf, [
    // header ----------------------------------
        0x00, 0x00,     // blockLength   0
        0x01, 0x00,     // templateId    1 = Ping
        0x5B, 0x00,     // schemaId      91
        0x02, 0x00      // version       2
    // body -----------------------------------
    //
    ]);
}

