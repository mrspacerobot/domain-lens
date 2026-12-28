//! MessagePack-RPC over the pipes of the embedded Neovim.

use std::io::{self, BufReader, Read, Write};

use rmpv::Value;

const REQUEST: u64 = 0;
const RESPONSE: u64 = 1;
const NOTIFICATION: u64 = 2;

#[derive(Debug)]
pub enum Message {
    Request {
        id: u64,
        method: String,
        params: Vec<Value>,
    },
    Response {
        id: u64,
        error: Value,
        result: Value,
    },
    Notification {
        method: String,
        params: Vec<Value>,
    },
}

pub fn request(id: u64, method: &str, params: Vec<Value>) -> Value {
    Value::Array(vec![
        REQUEST.into(),
        id.into(),
        method.into(),
        Value::Array(params),
    ])
}

pub fn response(id: u64, error: Value, result: Value) -> Value {
    Value::Array(vec![RESPONSE.into(), id.into(), error, result])
}

pub fn write(to: &mut impl Write, message: &Value) -> io::Result<()> {
    rmpv::encode::write_value(to, message)?;
    to.flush()
}

/// Calls `deliver` for each message until the pipe closes or carries something
/// that is not MessagePack-RPC.
pub fn read_all(from: impl Read, mut deliver: impl FnMut(Message) -> bool) {
    let mut from = BufReader::new(from);
    while let Ok(value) = rmpv::decode::read_value(&mut from) {
        let Some(message) = decode(value) else { break };
        if !deliver(message) {
            break;
        }
    }
}

fn decode(value: Value) -> Option<Message> {
    let Value::Array(parts) = value else {
        return None;
    };
    let mut parts = parts.into_iter();
    match parts.next()?.as_u64()? {
        REQUEST => Some(Message::Request {
            id: parts.next()?.as_u64()?,
            method: parts.next()?.as_str()?.to_owned(),
            params: array(parts.next()?)?,
        }),
        RESPONSE => Some(Message::Response {
            id: parts.next()?.as_u64()?,
            error: parts.next()?,
            result: parts.next()?,
        }),
        NOTIFICATION => Some(Message::Notification {
            method: parts.next()?.as_str()?.to_owned(),
            params: array(parts.next()?)?,
        }),
        _ => None,
    }
}

pub fn array(value: Value) -> Option<Vec<Value>> {
    match value {
        Value::Array(items) => Some(items),
        _ => None,
    }
}

/// Buffer lines travel as binary, so a byte Neovim holds is never re-encoded.
pub fn bytes(value: Value) -> Vec<u8> {
    match value {
        Value::String(text) => text.into_bytes(),
        Value::Binary(data) => data,
        _ => Vec::new(),
    }
}

pub fn map(entries: Vec<(&str, Value)>) -> Value {
    let entries = entries.into_iter();
    Value::Map(entries.map(|(key, value)| (key.into(), value)).collect())
}

pub fn field<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    let Value::Map(entries) = value else {
        return None;
    };
    let entry = entries.iter().find(|(key, _)| key.as_str() == Some(name));
    entry.map(|(_, value)| value)
}
