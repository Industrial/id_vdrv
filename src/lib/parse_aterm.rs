//! Classic Nix derivation ATerm, parsed by id_vstore's `drv` (the parser the Voltaic store
//! tools share), into this crate's [`Derivation`].

use crate::error::ParseError;
use crate::model::{Derivation, DerivationOutput};

/// Parse a `.drv` ATerm blob into a [`Derivation`]. Surrounding whitespace is skipped; the rest
/// is read exactly as Nix writes it (`\n`, `\r`, `\t` escapes, any other escaped byte as
/// itself), and must be UTF-8.
pub fn parse_drv_aterm(bytes: &[u8]) -> Result<Derivation, ParseError> {
  let start = bytes
    .iter()
    .position(|b| !b.is_ascii_whitespace())
    .unwrap_or(bytes.len());
  let end = bytes
    .iter()
    .rposition(|b| !b.is_ascii_whitespace())
    .map_or(start, |i| i + 1);
  let text = std::str::from_utf8(&bytes[start..end]).map_err(|e| ParseError::Invalid {
    offset: start + e.valid_up_to(),
    what: "derivation".into(),
    message: "not UTF-8".into(),
  })?;
  nix_store_core::drv::parse(text)
    .map(from_store_drv)
    .map_err(|message| parse_error(start, text.len(), message))
}

/// id_vstore's derivation in this crate's model: an empty output hash or algorithm is none,
/// the sets become sorted lists, and `system` is `platform`.
fn from_store_drv(d: nix_store_core::drv::Derivation) -> Derivation {
  Derivation {
    outputs: d
      .outputs
      .into_iter()
      .map(|(name, o)| {
        (
          name,
          DerivationOutput {
            path: o.path,
            hash_algo: nonempty(o.hash_algo),
            hash: nonempty(o.hash),
          },
        )
      })
      .collect(),
    input_drvs: d
      .input_drvs
      .into_iter()
      .map(|(drv, outputs)| (drv, outputs.into_iter().collect()))
      .collect(),
    input_srcs: d.input_srcs.into_iter().collect(),
    platform: d.system,
    builder: d.builder,
    args: d.args,
    env: d.env,
    name: None,
  }
}

/// id_vstore's message as a [`ParseError`]: input that ends inside a string is `Eof`, the rest
/// `Unexpected` at the byte the message names (offsets count the skipped whitespace).
fn parse_error(start: usize, len: usize, message: String) -> ParseError {
  if message.starts_with("unterminated") {
    return ParseError::Eof {
      offset: start + len,
    };
  }
  let offset = message
    .rsplit_once("at byte ")
    .and_then(|(_, n)| n.parse::<usize>().ok())
    .map_or(start, |n| start + n);
  ParseError::Unexpected { offset, message }
}

fn nonempty(s: String) -> Option<String> {
  if s.is_empty() { None } else { Some(s) }
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::fs;
  use std::path::PathBuf;

  fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
      .join("fixtures")
      .join(name)
  }

  #[test]
  fn parses_simple_fixture() {
    let bytes = fs::read_to_string(fixture_path("simple.drv")).unwrap();
    let drv = parse_drv_aterm(bytes.as_bytes()).unwrap();
    assert_eq!(drv.name(), Some("simple-1.0"));
    assert_eq!(
      drv.default_out_path(),
      Some("/nix/store/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-simple-1.0")
    );
    assert_eq!(drv.platform, "x86_64-linux");
    assert_eq!(drv.builder, "/bin/sh");
    assert_eq!(drv.input_srcs.len(), 1);
    assert_eq!(drv.input_drvs.len(), 1);
  }

  #[test]
  fn parses_escaped_quotes() {
    let input = br#"Derive([("out","/nix/store/x","","")],[],[],"x86_64-linux","/bin/sh",["say \"hi\""],[("name","pkg")])"#;
    let drv = parse_drv_aterm(input).unwrap();
    assert_eq!(drv.args, vec!["say \"hi\"".to_string()]);
  }

  #[test]
  fn rejects_missing_derive_prefix() {
    let err = parse_drv_aterm(b"NotDerive()").unwrap_err();
    assert!(matches!(err, ParseError::Unexpected { offset: 0, .. }));
  }

  #[test]
  fn rejects_truncated_input() {
    let err = parse_drv_aterm(b"Derive([").unwrap_err();
    assert!(matches!(
      err,
      ParseError::Eof { .. } | ParseError::Unexpected { .. }
    ));
  }

  #[test]
  fn trailing_whitespace_is_skipped() {
    let drv = parse_drv_aterm(b"Derive([],[],[],\"s\",\"b\",[],[])\n\n").unwrap();
    assert_eq!(drv.platform, "s");
  }

  #[test]
  fn offsets_count_the_skipped_whitespace() {
    let err = parse_drv_aterm(b"  Derive(x").unwrap_err();
    assert!(
      matches!(err, ParseError::Unexpected { offset: 9, .. }),
      "{err:?}"
    );
  }

  #[test]
  fn rejects_input_that_is_not_utf8() {
    let err = parse_drv_aterm(b" Derive([(\"\xff").unwrap_err();
    assert_eq!(
      err,
      ParseError::Invalid {
        offset: 11,
        what: "derivation".into(),
        message: "not UTF-8".into()
      }
    );
  }

  #[test]
  fn synthetic_minimal() {
    let s = concat!(
      "Derive([",
      "(\"out\",\"/nix/store/out\",\"\",\"\")",
      "],[],[],",
      "\"aarch64-linux\",\"/bin/sh\",[],",
      "[(\"name\",\"n\")])"
    );
    let drv = parse_drv_aterm(s.as_bytes()).unwrap();
    assert_eq!(drv.platform, "aarch64-linux");
    assert_eq!(drv.name(), Some("n"));
  }
}
