//! Nix base32 and hash compression, over id_vstore's `nixbase32` (libutil's `printHash32` and
//! `parseHash32`: five bits per character, the highest-numbered group first).

use crate::error::ParseError;

/// Nix base32 alphabet (no e, o, t, u).
pub const NIX_BASE32_ALPHABET: &str = "0123456789abcdfghijklmnpqrsvwxyz";

const HASH_LEN: usize = 20;
const HASH_STR_LEN: usize = 32;

/// Encode a 20-byte (compressed) hash as 32 nix-base32 characters; panics on other lengths.
pub fn nix_base32_encode(data: &[u8]) -> String {
  assert_eq!(data.len(), HASH_LEN);
  nix_store_core::nixbase32::encode(data)
}

/// Decode 32 nix-base32 characters into a 20-byte hash.
pub fn nix_base32_decode(encoded: &str) -> Result<[u8; HASH_LEN], ParseError> {
  if encoded.len() != HASH_STR_LEN {
    return Err(ParseError::Invalid {
      offset: 0,
      what: "base32".into(),
      message: format!("expected {HASH_STR_LEN} chars, got {}", encoded.len()),
    });
  }
  if let Some((i, ch)) = encoded
    .char_indices()
    .find(|(_, c)| !NIX_BASE32_ALPHABET.contains(*c))
  {
    return Err(ParseError::Invalid {
      offset: i,
      what: "base32".into(),
      message: format!("invalid char {ch:?}"),
    });
  }
  // 32 characters of the alphabet are exactly 160 bits: decode always gives 20 bytes.
  let mut out = [0u8; HASH_LEN];
  if let Some(bytes) = nix_store_core::nixbase32::decode(encoded) {
    out.copy_from_slice(&bytes);
  }
  Ok(out)
}

/// XOR-fold a digest into 20 bytes, as Nix does for store path hashes.
pub fn compress_hash(hash: &[u8]) -> [u8; HASH_LEN] {
  let mut out = [0u8; HASH_LEN];
  for (j, slot) in out.iter_mut().enumerate() {
    let mut n = 0u8;
    let mut i = j;
    while i < hash.len() {
      n ^= hash[i];
      i += HASH_LEN;
    }
    *slot = n;
  }
  out
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn encode_decode_roundtrip() {
    let data = [0xab; HASH_LEN];
    let enc = nix_base32_encode(&data);
    assert_eq!(enc.len(), HASH_STR_LEN);
    let dec = nix_base32_decode(&enc).unwrap();
    assert_eq!(dec, data);
  }

  #[test]
  fn encodes_as_nix_prints_it() {
    // The hash part of /nix/store/lfngsssysp6h1v4ccqg23c52s9sjl779-x
    // (`builtins.toFile "x" "y"`), decoded and encoded again.
    let part = "lfngsssysp6h1v4ccqg23c52s9sjl779";
    let bytes = nix_base32_decode(part).unwrap();
    assert_eq!(nix_base32_encode(&bytes), part);
    let mut one = [0u8; HASH_LEN];
    one[0] = 1;
    // libutil reads the last character first: byte 0's low bits are the last character.
    assert_eq!(nix_base32_encode(&one), "00000000000000000000000000000001");
  }

  #[test]
  fn compress_hash_xor_fold() {
    let digest = [0u8; 32];
    let c = compress_hash(&digest);
    assert_eq!(c, [0u8; HASH_LEN]);
    let mut varied = [0u8; 32];
    varied[20] = 0xff;
    let c2 = compress_hash(&varied);
    assert_eq!(c2[0], 0xff);
  }

  #[test]
  fn rejects_invalid_base32_char() {
    let mut bad = "0".repeat(HASH_STR_LEN);
    bad.replace_range(3..4, "e");
    assert_eq!(
      nix_base32_decode(&bad),
      Err(ParseError::Invalid {
        offset: 3,
        what: "base32".into(),
        message: "invalid char 'e'".into()
      })
    );
  }

  #[test]
  fn rejects_wrong_length() {
    assert!(nix_base32_decode("abc").is_err());
    assert_eq!(
      nix_base32_decode(&"z".repeat(HASH_STR_LEN)),
      Ok([0xff; HASH_LEN])
    );
  }
}
