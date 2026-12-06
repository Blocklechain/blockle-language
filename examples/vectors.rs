//! Emit the golden vectors for the `binomen` encoding.
//!
//!     cargo run -p blockle-radula --example vectors --release
//!
//! Writes JSON on stdout in the shape the other `docs/*-vectors.json` files
//! use, so the encoding is pinned against accidental change.

use blockle_radula::{Binomen, Nickname};

fn h(hex_str: &str) -> [u8; 32] {
    let mut out = [0u8; 32];
    hex::decode_to_slice(hex_str, &mut out).expect("32-byte hex");
    out
}

fn main() {
    let cases: Vec<(&str, [u8; 32])> = vec![
        ("mainnet genesis", h("069209f0e9e7cb0188975b2bfa0dfa1f7b0a76c0c3ac1da6e091afd263954b4e")),
        ("testnet genesis", h("08af871c08de67f7058e1cc278e5a85c4b103dadaa612d99d504397e31dda923")),
        ("all zero", [0u8; 32]),
        ("all ones", [0xffu8; 32]),
    ];

    println!("{{");
    println!("  \"encoding\": \"binomen-v1\",");
    println!("  \"wordlist\": \"gbif-gastropoda-2048\",");
    println!("  \"vectors\": [");
    for (i, (label, hash)) in cases.iter().enumerate() {
        let name = Binomen::encode(hash);
        assert_eq!(&name.decode().unwrap(), hash, "roundtrip must hold for {label}");
        let comma = if i + 1 == cases.len() { "" } else { "," };
        println!("    {{");
        println!("      \"label\": \"{label}\",");
        println!("      \"hash\": \"{}\",", hex::encode(hash));
        println!("      \"nickname\": \"{}\",", Nickname::of(hash).to_text());
        println!("      \"binomen\": \"{}\"", name.to_text());
        println!("    }}{comma}");
    }
    println!("  ]");
    println!("}}");
}
