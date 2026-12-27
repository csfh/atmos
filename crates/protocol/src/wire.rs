//! How atmosd and its windows write messages to each other: CBOR, a compact binary form of what
//! JSON can say, each message after its length in four bytes. `atmosd talk` shows them as text.

use std::io::{Error, ErrorKind, Read, Result, Write};

pub use ciborium::Value;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// The longest message. A longer one means that the other side speaks something else.
const LIMIT: u32 = 16 << 20;

pub fn write(mut to: impl Write, message: &impl Serialize) -> Result<()> {
    let mut framed = vec![0; 4];
    ciborium::into_writer(message, &mut framed).map_err(Error::other)?;
    let length = u32::try_from(framed.len() - 4).ok().filter(|&n| n <= LIMIT);
    let length = length.ok_or_else(|| Error::other("the message is too long"))?;
    framed[..4].copy_from_slice(&length.to_be_bytes());
    to.write_all(&framed)
}

/// The next message. `InvalidData` is for one that can't be read, `UnexpectedEof` for the end.
pub fn read<T: DeserializeOwned>(mut from: impl Read) -> Result<T> {
    let mut length = [0; 4];
    from.read_exact(&mut length)?;
    let length = u32::from_be_bytes(length);
    if length > LIMIT {
        return Err(Error::new(ErrorKind::InvalidData, "that is not a message from atmosd"));
    }
    let mut body = vec![0; length as usize];
    from.read_exact(&mut body)?;
    ciborium::from_reader(&body[..]).map_err(|e| Error::new(ErrorKind::InvalidData, e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value as Json, json};

    #[test]
    fn a_message_arrives_as_it_was_sent() {
        let mut both = Vec::new();
        let sent =
            [json!({"id": 1, "names": ["ü"], "value": 0.1, "at": 1_797_975_146_798_i64}), json!([true, null, -3])];
        sent.iter().for_each(|m| write(&mut both, m).unwrap());
        let mut from = &both[..];
        for want in sent {
            assert_eq!(read::<Json>(&mut from).unwrap(), want);
        }
        assert_eq!(read::<Json>(&mut from).unwrap_err().kind(), ErrorKind::UnexpectedEof);
        let foreign = read::<Json>(&b"{\"event\":\"hello\"}"[..]).unwrap_err();
        assert_eq!(foreign.kind(), ErrorKind::InvalidData);
    }
}
