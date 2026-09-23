//! Read-only verification tool for legacy (gen0) address derivation:
//! m/44'/972/{account}'/{type}'/{index}'
//!
//! Reads a mnemonic from stdin and prints receive and change addresses.
//! No network access, no storage, no transactions.
//! All derivation is delegated to the existing gen0 implementation.
//!
//! Usage: cargo run -p karlsen-wallet-core --example legacy_derive -- [count] [account_index]

use karlsen_addresses::Prefix as AddressPrefix;
use karlsen_bip32::{AddressType, ExtendedPrivateKey, Language, Mnemonic, SecretKey};
use karlsen_wallet_keys::derivation::gen0::{PubkeyDerivationManagerV0, WalletDerivationManagerV0};
use std::io::Read;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let count: u32 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(10);
    let account_index: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);

    // Mnemonic comes from stdin so it never appears in argv or shell history.
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input)?;
    let words = input.split_whitespace().collect::<Vec<_>>().join(" ");

    // Same master key derivation as create_xpub_from_mnemonic() in wallet/core/src/derivation.rs.
    let mnemonic = Mnemonic::new(words.as_str(), Language::English)?;
    let seed = mnemonic.to_seed("");
    let master = ExtendedPrivateKey::<SecretKey>::new(seed)?;

    // m/44'/972/{account}' via the gen0 implementation.
    let (account_key, attrs) =
        WalletDerivationManagerV0::derive_extended_key_from_master_key(master, false, account_index)?;

    for (label, address_type) in [("receive", AddressType::Receive), ("change", AddressType::Change)] {
        let type_index = address_type.index();
        // .../{type}' and then .../{index}' via the gen0 pubkey manager.
        let manager = WalletDerivationManagerV0::create_pubkey_manager(&account_key, address_type, &attrs)?;
        let keys = manager.derive_pubkey_range(0..count)?;
        for (index, key) in keys.iter().enumerate() {
            let address = PubkeyDerivationManagerV0::create_address(key, AddressPrefix::Mainnet, false)?;
            println!("{label:<8} m/44'/972/{account_index}'/{}'/{index}'  {address}", type_index);
        }
    }

    Ok(())
}
