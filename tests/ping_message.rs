use serde::Serializer;
use serde_sbe::sbe::*;

//
// <?xml version="1.0" encoding="UTF-8"?>
// <sbe:messageSchema xmlns:sbe="http://fixprotocol.io"
//                    package="example.minimal"
//                    id="1"
//                    version="0"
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
//     <sbe:message name="Ping" id="1" blockLength="0"/>
//
// </sbe:messageSchema>
//


// -------------------------------------------------------------
//   A P P L I C A T I O N     M O D E L
// -------------------------------------------------------------

// TODO #[derive(serde::Serialize)]
struct Ping;

impl serde::Serialize for Ping {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer
    {
        serializer.serialize_unit_struct("Ping")
    }
}


// -------------------------------------------------------------
//   I N T E G R A T I O N   T E S T
// -------------------------------------------------------------

#[ignore]
#[test]
fn should_build_schema_and_serialize_message() {

    let header_members = [
        CompositeMember::Type(SimpleType::new("blockLength", PrimitiveType::UInt16)),
        CompositeMember::Type(SimpleType::new("templateId", PrimitiveType::UInt16)),
        CompositeMember::Type(SimpleType::new("schemaId", PrimitiveType::UInt16)),
        CompositeMember::Type(SimpleType::new("version", PrimitiveType::UInt16))
    ];

    let types = [
        Encoding::Composite(CompositeType::new("messageHeader").with_members(&header_members))
    ];

    let messages = [
        Message::new("Ping", 1)
    ];

    let schema = MessageSchema::new(91, 2)
        .with_description("")
        .with_types(&types)
        .with_messages(&messages);

    // a stack-allocated fixed-size byte array buffer
    // serving the purpose of serialization sink
    let mut buf = [0u8; 8];

    // the serializable value
    let value = Ping {};

    // exercise the function under test
    let written = serde_sbe::to_slice::<_>(&value, &schema, &mut buf).unwrap();

    // make assertions against the contents of the sink
    assert_eq!(written, 8, "to_slice must report the octets it wrote");
    assert_eq!(buf, [
        0x00, 0x00,     // blockLength   0
        0x01, 0x00,     // templateId    1 = Ping
        0x5B, 0x00,     // schemaId      91
        0x02, 0x00      // version       2
    ]);
}

