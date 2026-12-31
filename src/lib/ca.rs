//! Content-addressed store paths, as libstore's `makeStorePath`, `makeFixedOutputPath` and
//! `makeTextPath` compute them (no NAR walker: the caller brings the digest). SHA-256 and
//! the base32 come from id_vstore.

use crate::error::ParseError;
use crate::hash::{compress_hash, nix_base32_encode};
use crate::store_path::StorePath;

/// How a fixed-output path's content was hashed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileIngestionMethod {
  /// The file's bytes.
  Flat,
  /// The NAR serialisation of the path.
  Recursive,
}

/// `makeStorePath`: the store path for `type_str` (`source`, `output:out`, `text:…`) over the
/// SHA-256 digest `hash_hex` (base-16) and `name`, in `store_dir`.
pub fn make_store_path(type_str: &str, hash_hex: &str, name: &str, store_dir: &str) -> StorePath {
  let fingerprint = format!("{type_str}:sha256:{hash_hex}:{store_dir}:{name}");
  let digest = nix_store_core::hash::digest(fingerprint.as_bytes());
  StorePath {
    hash: nix_base32_encode(&compress_hash(&digest.bytes)),
    name: name.to_string(),
  }
}

/// `makeFixedOutputPath` for a SHA-256 content hash: a recursive one is a `source` path over
/// the digest itself; a flat one is an `output:out` path over the digest of
/// `fixed:out:sha256:<hex>:`. Other algorithms are refused.
pub fn fixed_output_path(
  name: &str,
  method: FileIngestionMethod,
  hash_algo: &str,
  digest_bytes: &[u8],
  store_dir: &str,
) -> Result<StorePath, ParseError> {
  if hash_algo != "sha256" {
    return Err(ParseError::Invalid {
      offset: 0,
      what: "hash_algo".into(),
      message: format!("unsupported algo {hash_algo}"),
    });
  }
  let hash_hex = nix_store_core::nixbase32::encode_hex(digest_bytes);
  Ok(match method {
    FileIngestionMethod::Recursive => make_store_path("source", &hash_hex, name, store_dir),
    FileIngestionMethod::Flat => {
      let inner = nix_store_core::hash::digest(format!("fixed:out:sha256:{hash_hex}:").as_bytes());
      let inner_hex = nix_store_core::hash::to_base16(&inner);
      make_store_path("output:out", &inner_hex, name, store_dir)
    }
  })
}

/// `makeTextPath`: the path `builtins.toFile` gives a text whose SHA-256 is `digest_hex`,
/// with its references (sorted) in the type.
pub fn text_path(
  name: &str,
  digest_hex: &str,
  references: &[String],
  store_dir: &str,
) -> StorePath {
  let mut refs = references.to_vec();
  refs.sort();
  let type_str = refs
    .iter()
    .fold(String::from("text"), |t, r| format!("{t}:{r}"));
  make_store_path(&type_str, digest_hex, name, store_dir)
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::store_path::{DEFAULT_STORE_DIR, parse_store_path};
  use rstest::rstest;

  fn full(sp: &StorePath) -> String {
    sp.full_path(DEFAULT_STORE_DIR)
  }

  #[test]
  fn make_store_path_roundtrip_format() {
    let sp = make_store_path("source", "deadbeef", "hello-1.0", DEFAULT_STORE_DIR);
    let parsed = parse_store_path(&full(&sp), DEFAULT_STORE_DIR).unwrap();
    assert_eq!(parsed.hash, sp.hash);
    assert_eq!(parsed.name, sp.name);
    assert_eq!(sp.hash.len(), 32);
  }

  // What Nix 2.31 evaluates a fixed-output `derivation { name = "foo"; outputHashMode = …;
  // outputHashAlgo = "sha256"; outputHash = "11…11"; }`'s outPath to.
  #[rstest]
  #[case(
    FileIngestionMethod::Flat,
    "/nix/store/i7jvzsb6jjszvc70n80b0nvknww4kyj4-foo"
  )]
  #[case(
    FileIngestionMethod::Recursive,
    "/nix/store/ak8aixn8h53kdiigdfprw35vfyb2a2dk-foo"
  )]
  fn fixed_output_paths_are_nix_s(#[case] method: FileIngestionMethod, #[case] want: &str) {
    let sp = fixed_output_path("foo", method, "sha256", &[0x11; 32], DEFAULT_STORE_DIR).unwrap();
    assert_eq!(full(&sp), want);
  }

  #[test]
  fn text_path_is_builtins_to_file_s() {
    // builtins.toFile "x" "y"; sha256("y") in base-16.
    let digest = "a1fce4363854ff888cff4b8e7875d600c2682390412a8cf79b37d0b11148b0fa";
    let sp = text_path("x", digest, &[], DEFAULT_STORE_DIR);
    assert_eq!(full(&sp), "/nix/store/lfngsssysp6h1v4ccqg23c52s9sjl779-x");
  }

  #[test]
  fn text_path_references_are_sorted_into_the_type() {
    let a: Vec<String> = vec!["/nix/store/b".into(), "/nix/store/a".into()];
    let b: Vec<String> = vec!["/nix/store/a".into(), "/nix/store/b".into()];
    assert_eq!(
      text_path("t", "abc123", &a, DEFAULT_STORE_DIR),
      text_path("t", "abc123", &b, DEFAULT_STORE_DIR)
    );
    assert_ne!(
      text_path("t", "abc123", &a, DEFAULT_STORE_DIR),
      text_path("t", "abc123", &[], DEFAULT_STORE_DIR)
    );
  }

  #[test]
  fn fixed_output_rejects_unknown_algo() {
    let err = fixed_output_path(
      "x",
      FileIngestionMethod::Flat,
      "md5",
      &[0],
      DEFAULT_STORE_DIR,
    )
    .unwrap_err();
    assert!(matches!(err, ParseError::Invalid { .. }));
  }
}
