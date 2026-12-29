//! A caller that binds a field's type to one read and one write of a configured format, as a
//! schema's serializer does: the facets of a type make one format, and each type the field may be
//! is bound to a read of the shape `(&str) -> Result<V, E>` and a write of the shape
//! `(&mut String, &V) -> Result<(), E>`, found by the type and by no name. A caller's own type is
//! bound through the read by a value function. It uses the public surface alone.

use ltr8_bytes::{BuildError, BytesFormat, BytesParserError, Encoding};

/// The facets a schema gives a type of octets, as a serializer holds them.
#[derive(Clone, Copy)]
struct Facets {
    encoding: Encoding,
    length: Option<u64>,
    lenient: bool,
}

impl Facets {
    fn format(self) -> Result<BytesFormat, BuildError> {
        let mut builder = BytesFormat::builder()
            .encoding(self.encoding)
            .allow_missing_padding(self.lenient);
        if let Some(length) = self.length {
            builder = builder.length(length);
        }
        builder.build()
    }
}

/// A caller's error, made at the call from the library's and the text the caller gave.
#[derive(Debug, PartialEq)]
struct FieldError {
    text: Option<String>,
    error: BytesParserError,
}

type Read<V> = Box<dyn Fn(&str) -> Result<V, FieldError>>;
type Write<V> = Box<dyn Fn(&mut String, &V) -> Result<(), FieldError>>;

/// A field's read and write of one type.
struct Binding<V> {
    read: Read<V>,
    write: Write<V>,
}

/// What a field's type is bound by: the one read and the one write of a format for that type.
trait Bound: Sized + 'static {
    fn bind(format: BytesFormat) -> Binding<Self>;
}

fn refused(text: &str) -> impl Fn(BytesParserError) -> FieldError + '_ {
    move |error| FieldError {
        text: Some(text.to_owned()),
        error,
    }
}

fn unwritten(error: BytesParserError) -> FieldError {
    FieldError { text: None, error }
}

/// The octets, the library's own type.
impl Bound for Vec<u8> {
    fn bind(format: BytesFormat) -> Binding<Self> {
        Binding {
            read: Box::new(move |text| format.read(text).map_err(refused(text))),
            write: Box::new(move |sink, octets| format.write(sink, octets).map_err(unwritten)),
        }
    }
}

/// The text as given.
impl Bound for String {
    fn bind(format: BytesFormat) -> Binding<Self> {
        Binding {
            read: Box::new(move |text| {
                format
                    .read_str(text)
                    .map(str::to_owned)
                    .map_err(refused(text))
            }),
            write: Box::new(move |sink, text| format.write_str(sink, text).map_err(unwritten)),
        }
    }
}

/// A caller's own type: a key of 16 octets, made by the read by a value function and written by
/// its octets.
#[derive(Debug, PartialEq)]
struct Key([u8; 16]);

impl Bound for Key {
    fn bind(format: BytesFormat) -> Binding<Self> {
        Binding {
            read: Box::new(move |text| {
                format
                    .read_value(text, |octets| {
                        Key(octets.try_into().expect("a format of length 16"))
                    })
                    .map_err(refused(text))
            }),
            write: Box::new(move |sink, key| format.write(sink, &key.0).map_err(unwritten)),
        }
    }
}

fn round_trip<V: Bound + PartialEq + std::fmt::Debug>(facets: Facets, text: &str) -> V {
    let binding = V::bind(facets.format().expect("facets that make a format"));
    let value = (binding.read)(text).expect("a text the format reads");
    let mut written = String::new();
    (binding.write)(&mut written, &value).expect("a value the format writes");
    assert_eq!((binding.read)(&written).as_ref(), Ok(&value));
    value
}

#[test]
fn each_type_is_bound_to_one_read_and_one_write_of_a_format() {
    let key = Facets {
        encoding: Encoding::Base64Url,
        length: Some(16),
        lenient: true,
    };
    let text = "AAECAwQFBgcICQoLDA0ODw";
    let octets: Vec<u8> = round_trip(key, text);
    assert_eq!(octets, (0..16).collect::<Vec<u8>>());
    let as_given: String = round_trip(key, text);
    assert_eq!(as_given, text);
    let made: Key = round_trip(key, text);
    assert_eq!(made.0.to_vec(), octets);

    // A refusal is the caller's own error, holding the text it gave.
    let binding = Key::bind(key.format().unwrap());
    let refusal = (binding.read)("AAEC").unwrap_err();
    assert_eq!(refusal.text.as_deref(), Some("AAEC"));
    assert!(matches!(refusal.error, BytesParserError::Length { .. }));
    let binding = Vec::<u8>::bind(key.format().unwrap());
    let refusal = (binding.write)(&mut String::new(), &vec![0; 15]).unwrap_err();
    assert_eq!(refusal.text, None);
    assert!(matches!(
        refusal.error,
        BytesParserError::Length {
            count: 15,
            bound: 16,
            ..
        }
    ));
}
