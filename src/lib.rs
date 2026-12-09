#![forbid(unsafe_code)]
// A Party's Stream is read here, so no count or index taken from it wraps or
// panics; the tests' own made-up input is left to them.
#![cfg_attr(
    not(test),
    warn(clippy::arithmetic_side_effects, clippy::indexing_slicing)
)]

//! The TOML content contract — a technology of `xmip-core-contract`.
//!
//! Two claims (ADR-0042): **well-formedness is a given** — every Stream is
//! parsed as TOML and a failure names its line and column — and **conformance
//! is a given once the contract is named** — a Receive or Send Location that
//! refers to this contract with a layout bound has every Stream held to the
//! keys and types the layout names. A bare contract is the first claim alone.
//!
//! The layout language is the small TOML document [`layout`] documents: a
//! required key per leaf, its type as the value, nested by dotted path.
//!
//! **Built with its `declaration` feature alone** the crate is
//! [`declaration`].

#[cfg(feature = "declaration")]
pub mod declaration;

#[cfg(feature = "default")]
pub mod layout;

#[cfg(feature = "default")]
use contract::{
    Contract, ContractDescriptor, ContractError, ContractFactory, ContractId, ValidationIssue,
    ValidationResult,
};
#[cfg(feature = "default")]
use layout::Layout;
#[cfg(feature = "default")]
use stream::Stream;
#[cfg(feature = "default")]
use toml::Table;
#[cfg(feature = "default")]
use xcore::settings::Settings;

#[cfg(feature = "default")]
const REPRESENTATION: &str = "application/toml";

/// The TOML contract, bare or bound to a layout.
#[cfg(feature = "default")]
#[derive(Debug)]
pub struct Toml {
    descriptor: ContractDescriptor,
    layout: Option<Layout>,
}

#[cfg(feature = "default")]
impl Toml {
    /// Well-formedness only.
    #[must_use]
    pub fn new() -> Self {
        Self {
            descriptor: descriptor("toml".to_string()),
            layout: None,
        }
    }

    /// Well-formedness and conformance to `layout`, named `name` in the
    /// descriptor.
    #[must_use]
    pub fn with_layout(name: &str, layout: Layout) -> Self {
        Self {
            descriptor: descriptor(format!("toml:{name}")),
            layout: Some(layout),
        }
    }

    /// Whether a layout is bound.
    #[must_use]
    pub const fn is_bound(&self) -> bool {
        self.layout.is_some()
    }
}

#[cfg(feature = "default")]
impl Default for Toml {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "default")]
fn descriptor(id: String) -> ContractDescriptor {
    ContractDescriptor {
        id: ContractId(id),
        version: "1".to_string(),
        representation: REPRESENTATION.to_string(),
    }
}

#[cfg(feature = "default")]
impl Contract for Toml {
    fn descriptor(&self) -> &ContractDescriptor {
        &self.descriptor
    }

    fn identify(&self, stream: &Stream) -> Result<bool, ContractError> {
        if let Some(media_type) = stream.media_type() {
            return Ok(is_toml_media_type(media_type));
        }
        Ok(contract::text(stream)?.is_ok_and(looks_like_toml))
    }

    fn validate(&self, stream: &Stream) -> Result<ValidationResult, ContractError> {
        let text = contract::text(stream)?
            .map_err(|error| ContractError::new(format!("not UTF-8 text: {error}")))?;
        let document = match text.parse::<Table>() {
            Ok(document) => document,
            Err(error) => return Ok(malformed(text, &error)),
        };
        let issues = self
            .layout
            .as_ref()
            .map_or_else(Vec::new, |layout| layout.check(&document));
        Ok(ValidationResult::of(issues))
    }
}

#[cfg(feature = "default")]
fn is_toml_media_type(media_type: &str) -> bool {
    let essence = contract::media::essence(media_type);
    essence.eq_ignore_ascii_case("application/toml") || essence.ends_with("+toml")
}

/// The first line that is neither blank nor a comment is a table header or a
/// `key = value` with a TOML-shaped key.
#[cfg(feature = "default")]
fn looks_like_toml(text: &str) -> bool {
    let Some(line) = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))
    else {
        return false;
    };
    if line.starts_with('[') {
        return line.ends_with(']');
    }
    line.split_once('=').is_some_and(|(key, _)| {
        let key = key.trim();
        !key.is_empty()
            && key.chars().all(|c| {
                c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '"' | '\'' | ' ')
            })
    })
}

#[cfg(feature = "default")]
fn malformed(text: &str, error: &toml::de::Error) -> ValidationResult {
    // A span that is not the text's places nothing, rather than panicking.
    let before = error
        .span()
        .and_then(|span| text.get(..span.start.min(text.len())));
    let path = before.map(|before| {
        let line = before.matches('\n').count().saturating_add(1);
        let last = before.rsplit_once('\n').map_or(before, |(_, last)| last);
        let column = last.chars().count().saturating_add(1);
        format!("line {line} column {column}")
    });
    ValidationResult::of(vec![ValidationIssue::new(
        "malformed",
        format!("not valid TOML: {}", error.message()),
        path,
    )])
}

/// Loads the contract a Location names: `toml` or an empty reference is the
/// bare contract, anything else is the path of a layout file.
#[cfg(feature = "default")]
#[derive(Debug)]
pub struct TomlFactory;

#[cfg(feature = "default")]
impl ContractFactory for TomlFactory {
    fn technology(&self) -> &'static str {
        declaration::NAME
    }

    fn settings(&self) -> &'static Settings {
        declaration::SETTINGS
    }

    fn load(&self, reference: &str) -> Result<Box<dyn Contract>, ContractError> {
        let reference = reference.trim();
        if reference.is_empty() || reference == self.technology() {
            return Ok(Box::new(Toml::new()));
        }
        let text = std::fs::read_to_string(reference).map_err(|error| {
            ContractError::new(format!("cannot read layout {reference}: {error}"))
        })?;
        let layout = Layout::parse(&text)
            .map_err(|error| ContractError::new(format!("layout {reference}: {error}")))?;
        let name = std::path::Path::new(reference)
            .file_stem()
            .and_then(std::ffi::OsStr::to_str)
            .unwrap_or(reference);
        Ok(Box::new(Toml::with_layout(name, layout)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use contract::fixture::stream_as as stream;
    use xcore::StreamId;

    fn service_layout() -> Layout {
        Layout::parse("service.name = \"string\"\nservice.port = \"integer\"")
            .expect("the layout should load")
    }

    #[test]
    fn the_bare_contract_holds_well_formed_toml_and_names_where_it_breaks() {
        let bare = Toml::new();
        assert!(!bare.is_bound());
        assert_eq!(bare.descriptor().id.0, "toml");
        let held = bare
            .validate(&stream("[any]\nshape = true", None))
            .expect("the Stream should be judged");
        assert!(held.valid, "{:?}", held.issues);
        let broken = bare
            .validate(&stream("[service]\nname = \"a\"\nport = \n", None))
            .expect("the Stream should be judged");
        assert!(!broken.valid);
        assert_eq!(broken.issues[0].code, "malformed");
        assert!(
            broken.issues[0]
                .path
                .as_deref()
                .is_some_and(|path| path.starts_with("line 3 column ")),
            "{:?}",
            broken.issues[0].path
        );
        let bytes = Stream::new(StreamId::new(2), vec![0xff, 0xfe], None);
        assert!(
            bare.validate(&bytes).is_err(),
            "not text is an error, not an issue"
        );
    }

    #[test]
    fn the_bound_contract_holds_the_layout_and_names_every_departure() {
        let bound = Toml::with_layout("service", service_layout());
        assert!(bound.is_bound());
        assert_eq!(bound.descriptor().id.0, "toml:service");
        let held = bound
            .validate(&stream(
                "[service]\nname = \"edge\"\nport = 80\nextra = 1",
                None,
            ))
            .expect("the Stream should be judged");
        assert!(held.valid, "{:?}", held.issues);
        let departed = bound
            .validate(&stream("[service]\nname = 1", None))
            .expect("the Stream should be judged");
        assert!(!departed.valid);
        let codes: Vec<(&str, Option<&str>)> = departed
            .issues
            .iter()
            .map(|issue| (issue.code.as_ref(), issue.path.as_deref()))
            .collect();
        assert_eq!(
            codes,
            vec![
                ("type", Some("service.name")),
                ("required", Some("service.port"))
            ]
        );
    }

    #[test]
    fn identifies_by_media_type_or_by_the_first_line() {
        let bare = Toml::new();
        let is = |text: &str, media: Option<&str>| {
            bare.identify(&stream(text, media))
                .expect("the Stream should be looked at")
        };
        assert!(is("x", Some("application/toml")));
        assert!(is("x", Some("application/toml; charset=utf-8")));
        assert!(!is("[a]", Some("text/csv")));
        assert!(is("# comment\n\n[service]\nname = \"a\"", None));
        assert!(is("name = \"a\"", None));
        assert!(is("service.name = \"a\"", None));
        assert!(!is("name: a", None));
        assert!(!is("{\"name\": \"a\"}", None));
        assert!(!is("", None));
    }

    #[test]
    fn the_factory_loads_bare_and_bound_and_refuses_a_bad_layout() {
        let factory = TomlFactory;
        assert_eq!(factory.technology(), "toml");
        assert_eq!(
            factory
                .load("")
                .expect("an empty reference should load the bare contract")
                .descriptor()
                .id
                .0,
            "toml"
        );
        assert_eq!(
            factory
                .load("toml")
                .expect("the technology's name should load the bare contract")
                .descriptor()
                .id
                .0,
            "toml"
        );
        let dir = file::temporary::Folder::new("contract-toml");
        let file = dir.join("service.layout.toml");
        std::fs::write(&file, "service.name = \"string\"")
            .expect("the layout file should be written");
        let bound = factory
            .load(file.to_str().expect("the temporary path should be UTF-8"))
            .expect("the reference should open the bound contract");
        assert_eq!(bound.descriptor().id.0, "toml:service.layout");
        let bad = dir.join("bad.layout.toml");
        std::fs::write(&bad, "service.name = \"text\"").expect("the layout file should be written");
        let refused = factory
            .load(bad.to_str().expect("the temporary path should be UTF-8"))
            .err()
            .expect("a layout naming an unknown type should be refused");
        assert!(refused.message.contains("service.name asks for \"text\""));
        assert!(
            factory
                .load(
                    dir.join("missing.toml")
                        .to_str()
                        .expect("the temporary path should be UTF-8")
                )
                .is_err()
        );
    }

    #[test]
    fn the_cluster_sample_is_well_formed_and_holds_its_service_layout() {
        let sample = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../operation/gui/samples/cluster.xmip");
        let Ok(text) = std::fs::read_to_string(&sample) else {
            eprintln!("sample {} is absent; skipped", sample.display());
            return;
        };
        let bare = Toml::new();
        let held = bare
            .validate(&stream(&text, Some("application/toml")))
            .expect("the Stream should be judged");
        assert!(held.valid, "{:?}", held.issues);
        let layout = Layout::parse(
            "service.name = \"string\"\nservice.cluster_name = \"string\"\n\
             modules = \"array\"\nreceive_locations = \"array\"",
        )
        .expect("the layout should load");
        let bound = Toml::with_layout("example", layout);
        let held = bound
            .validate(&stream(&text, None))
            .expect("the Stream should be judged");
        assert!(held.valid, "{:?}", held.issues);
    }

    #[test]
    fn toml_declares_its_settings_and_reads_through_them() {
        use declaration::SETTINGS;
        use xcore::settings::{Applies, given};
        SETTINGS.assert_sound();
        assert!(TomlFactory.open(Applies::Both, &[]).is_ok(), "bare");
        let unread = TomlFactory
            .open(
                Applies::Receive,
                &[given("reference", "/no/such/service.toml")],
            )
            .err()
            .expect("an unread file should be refused");
        assert!(
            unread.message.contains("/no/such/service.toml"),
            "{}",
            unread.message
        );
        let refused = TomlFactory
            .open(Applies::Send, &[given("unheard_of", "x")])
            .err()
            .expect("an unknown setting should be refused");
        assert!(
            refused.message.contains("unheard_of"),
            "{}",
            refused.message
        );
    }
}
