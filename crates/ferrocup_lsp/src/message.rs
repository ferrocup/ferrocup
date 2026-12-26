//! What a message says: which kind it is, the fields of it that the server uses, and the messages
//! the server writes.
//!
//! A message is read in two steps, first the JSON and then the fields, so a field that the server
//! does not use is never looked at. JSON-RPC 2.0 and the Language Server Protocol specification,
//! version 3.17, "Base Protocol", describe the kinds of message.
//
// The source of `gen-lsp-types` 0.11.0 (MIT) was read for the types it declares. Its own functions
// that build a whole message panic when a value can't be written, so they are not used.

use std::fmt;

use gen_lsp_types::{Diagnostic, ErrorCodes, MessageType, PublishDiagnosticsParams};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

/// A message from the editor.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Incoming {
    /// It asks for an answer.
    Request {
        /// What the answer is sent under.
        id: RequestId,
        /// What is asked for.
        method: String,
        /// What it is asked with.
        params: Params,
    },
    /// It gets no answer. The protocol calls it a notification.
    Notice {
        /// What the editor tells.
        method: String,
        /// The rest of what it tells.
        params: Params,
    },
    /// The answer to a request of the server's own.
    Answer {
        /// The id of the request, or null when the editor could not read it.
        id: Value,
        /// The error, when it is one.
        error: Option<Params>,
    },
}

/// Why the body of a message was not understood.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MessageError {
    /// It is not JSON in UTF-8.
    NotJson,
    /// It is JSON, but no request, no notice and no answer.
    NotAMessage,
}

impl fmt::Display for MessageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotJson => "the message is not JSON",
            Self::NotAMessage => "the message is not a request, a notification or a response",
        })
    }
}

impl std::error::Error for MessageError {}

/// The id of a request, which its answer gives back as it is: a whole number or a string.
//
// The protocol allows no other id. A fraction is refused, because it could come back as another
// one: a number that is not whole is held as a binary fraction.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct RequestId(Value);

impl RequestId {
    fn new(value: Value) -> Option<Self> {
        let is_id = value.is_string() || value.is_i64() || value.is_u64();
        is_id.then_some(Self(value))
    }

    /// Whether `value`, from another message, is this id.
    pub(crate) fn is(&self, value: &Value) -> bool {
        self.0 == *value
    }
}

/// The parameters of a message, from which each field the server uses is taken by its name.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Params(Value);

/// A field that is missing, or that is not what the protocol says it is.
///
/// It names the field and never holds what was there, which may be the text of a document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FieldError {
    path: String,
}

impl fmt::Display for FieldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "`{}` is missing or cannot be read", self.path)
    }
}

impl std::error::Error for FieldError {}

impl Params {
    /// The fields that `value` holds.
    pub(crate) fn new(value: Value) -> Self {
        Self(value)
    }

    /// Whether there is a field at `path`, whatever its value, null included.
    pub(crate) fn has(&self, path: &[&str]) -> bool {
        path.iter()
            .try_fold(&self.0, |value, name| value.get(name))
            .is_some()
    }

    /// Takes the field at `path` out: the first name is one of the parameters, and each name after
    /// it is a field of the one before.
    ///
    /// # Errors
    ///
    /// Refuses a field that is missing or that is no `T`.
    pub(crate) fn take<T: DeserializeOwned>(&mut self, path: &[&str]) -> Result<T, FieldError> {
        path.iter()
            .try_fold(&mut self.0, |value, name| value.get_mut(name))
            .and_then(|value| serde_json::from_value(value.take()).ok())
            .ok_or_else(|| FieldError {
                path: path.join("."),
            })
    }
}

/// Reads the body of a message.
///
/// # Errors
///
/// Refuses a body that is not JSON, and one that is no message.
pub(crate) fn read(body: &[u8]) -> Result<Incoming, MessageError> {
    let value = serde_json::from_slice(body).map_err(|_| MessageError::NotJson)?;
    let Value::Object(mut fields) = value else {
        return Err(MessageError::NotAMessage);
    };
    let id = fields.remove("id");
    match (fields.remove("method"), id) {
        (Some(Value::String(method)), None) => Ok(Incoming::Notice {
            method,
            params: params(&mut fields),
        }),
        (Some(Value::String(method)), Some(id)) => Ok(Incoming::Request {
            id: RequestId::new(id).ok_or(MessageError::NotAMessage)?,
            method,
            params: params(&mut fields),
        }),
        // An answer to a message whose id could not be read has the id null.
        (None, Some(id)) if fields.contains_key("result") || fields.contains_key("error") => {
            Ok(Incoming::Answer {
                id,
                // Some editors write a null error beside a result.
                error: fields
                    .remove("error")
                    .filter(|error| !error.is_null())
                    .map(Params),
            })
        }
        _ => Err(MessageError::NotAMessage),
    }
}

fn params(fields: &mut Map<String, Value>) -> Params {
    Params(fields.remove("params").unwrap_or_default())
}

/// The body of the message that answers the request `id` with `result`.
pub(crate) fn answer(id: &RequestId, result: &impl Serialize) -> Vec<u8> {
    match serde_json::to_value(result) {
        Ok(result) => body(&json!({ "jsonrpc": "2.0", "id": id.0, "result": result })),
        // None of the types that the server answers with can fail to be written.
        Err(_) => error(
            Some(id),
            ErrorCodes::InternalError,
            "the answer could not be written",
        ),
    }
}

/// The body of the message that answers the request `id` with an error. Without an id, it is about
/// a message whose id could not be read.
pub(crate) fn error(id: Option<&RequestId>, code: impl Into<i32>, message: &str) -> Vec<u8> {
    let id = id.map_or(&Value::Null, |id| &id.0);
    let code: i32 = code.into();
    body(&json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }))
}

/// The body of a request of the server's own. The editor's answer has the same `id`.
pub(crate) fn request(id: &str, method: &str, params: &Value) -> Vec<u8> {
    body(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))
}

/// The body of the notice that gives the problems of a document, which take the place of those that it
/// had. `version` is that of the text they are for.
pub(crate) fn problems(uri: &str, version: Option<i32>, problems: Vec<Diagnostic>) -> Vec<u8> {
    let params = PublishDiagnosticsParams::new(uri.into(), version, problems);
    notice("textDocument/publishDiagnostics", &json!(params))
}

/// The body of a notice that carries `text`, which a person should be able to read or must see:
/// `window/logMessage` or `window/showMessage`.
pub(crate) fn window(method: &str, kind: MessageType, text: &str) -> Vec<u8> {
    let kind = u32::from(kind);
    notice(method, &json!({ "type": kind, "message": text }))
}

fn notice(method: &str, params: &Value) -> Vec<u8> {
    body(&json!({ "jsonrpc": "2.0", "method": method, "params": params }))
}

fn body(message: &Value) -> Vec<u8> {
    message.to_string().into_bytes()
}

#[cfg(test)]
mod tests {
    use gen_lsp_types::{ErrorCodes, Position, Range};
    use serde_json::{Value, json};

    use super::{Incoming, MessageError, Params, RequestId, answer, error, read};

    fn read_json(message: &Value) -> Result<Incoming, MessageError> {
        read(message.to_string().as_bytes())
    }

    fn written(body: &[u8]) -> Value {
        serde_json::from_slice(body).unwrap()
    }

    #[test]
    fn a_request_has_an_id_and_a_notice_has_none() {
        let params = || Params(json!({ "a": 1 }));
        for id in [json!(1), json!(-7), json!("one"), json!(u64::MAX)] {
            assert_eq!(
                read_json(&json!({ "id": id, "method": "m", "params": { "a": 1 }, "x": [] })),
                Ok(Incoming::Request {
                    id: RequestId(id),
                    method: "m".to_owned(),
                    params: params(),
                })
            );
        }
        assert_eq!(
            read_json(&json!({ "method": "m", "params": { "a": 1 } })),
            Ok(Incoming::Notice {
                method: "m".to_owned(),
                params: params(),
            })
        );
        assert_eq!(
            read_json(&json!({ "method": "exit" })),
            Ok(Incoming::Notice {
                method: "exit".to_owned(),
                params: Params::default(),
            })
        );
    }

    #[test]
    fn an_answer_has_a_result_or_an_error() {
        let error = || json!({ "code": 1, "message": "no" });
        for (message, id, error) in [
            (json!({ "id": 1, "result": null }), json!(1), None),
            (
                json!({ "id": 1, "result": null, "error": null }),
                json!(1),
                None,
            ),
            (
                json!({ "id": "a", "error": error() }),
                json!("a"),
                Some(Params(error())),
            ),
            (
                json!({ "id": null, "error": error() }),
                Value::Null,
                Some(Params(error())),
            ),
        ] {
            assert_eq!(read_json(&message), Ok(Incoming::Answer { id, error }));
        }
    }

    #[test]
    fn json_that_is_no_message_is_refused() {
        for message in [
            json!(null),
            json!("exit"),
            json!([]),
            json!([{ "method": "exit" }]),
            json!({}),
            json!({ "id": 1 }),
            json!({ "result": 1 }),
            json!({ "method": 1 }),
            json!({ "id": 1, "method": null, "result": 1 }),
            json!({ "id": null, "method": "shutdown" }),
            json!({ "id": 1.5, "method": "shutdown" }),
            json!({ "id": { "a": 1 }, "method": "shutdown" }),
        ] {
            assert_eq!(
                read_json(&message),
                Err(MessageError::NotAMessage),
                "{message}"
            );
        }
    }

    #[test]
    fn what_is_not_json_is_refused() {
        let lone_surrogate = [r#"{"method":""#, "\\", r#"ud834"}"#].concat();
        let deep = "[".repeat(100_000);
        for body in ["", "{", "{} {}", "\u{FEFF}{}", &lone_surrogate, &deep] {
            assert_eq!(read(body.as_bytes()), Err(MessageError::NotJson));
        }
        assert_eq!(read(b"\"\xFF\""), Err(MessageError::NotJson));
    }

    #[test]
    fn a_field_is_taken_by_its_path() {
        let mut params = Params(json!({
            "textDocument": { "uri": "file:///A.java", "version": "odd" },
            "range": { "start": { "line": 1, "character": 2 }, "end": { "line": 3, "character": 4 } },
            "nothing": null,
        }));
        assert_eq!(
            params.take(&["textDocument", "uri"]),
            Ok("file:///A.java".to_owned())
        );
        assert_eq!(
            params.take(&["range"]),
            Ok(Range::new(Position::new(1, 2), Position::new(3, 4)))
        );
        assert_eq!(params.take::<Option<i32>>(&["nothing"]), Ok(None));
        assert!(params.has(&["nothing"]));
        assert!(!params.has(&["textDocument", "text"]));
        assert!(!params.has(&["nothing", "more"]));
    }

    #[test]
    fn a_field_that_cannot_be_read_is_named_and_its_value_is_not() {
        let mut params = Params(json!({ "textDocument": { "version": "odd" } }));
        let error = params
            .take::<i32>(&["textDocument", "version"])
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "`textDocument.version` is missing or cannot be read"
        );
        assert!(params.take::<String>(&["textDocument", "uri"]).is_err());
        assert!(Params::default().take::<String>(&["uri"]).is_err());
        assert!(Params(json!([1])).take::<i32>(&["0"]).is_err());
    }

    #[test]
    fn an_answer_gives_the_id_back_as_it_came() {
        for id in [json!(1), json!("1"), json!(i64::MIN)] {
            let id = RequestId::new(id).unwrap();
            assert_eq!(
                written(&answer(&id, &["é"])),
                json!({ "jsonrpc": "2.0", "id": id.0, "result": ["é"] })
            );
        }
    }

    #[test]
    fn an_error_has_the_code_of_the_protocol_and_an_id_or_null() {
        let id = RequestId::new(json!(4)).unwrap();
        assert_eq!(
            written(&error(Some(&id), ErrorCodes::MethodNotFound, "no")),
            json!({ "jsonrpc": "2.0", "id": 4, "error": { "code": -32601, "message": "no" } })
        );
        assert_eq!(
            written(&error(None, ErrorCodes::ParseError, "no")),
            json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "no" } })
        );
    }
}
