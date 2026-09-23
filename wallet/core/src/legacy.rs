//!
//! Legacy (gen0) key derivation helpers for migrating funds away from the
//! deprecated `m/44'/972/{account}'/{type}'/{index}'` scheme used by
//! Karlsen-Desktop and the old wallet.karlsencoin.org web wallet.
//!
//! All derivation is delegated to `karlsen_wallet_keys::derivation::gen0`.
//! Private keys are derived on demand and are verified against the
//! public-key derivation path before they are returned.
//!

use crate::result::Result;
use karlsen_addresses::{Address, Prefix};
use karlsen_bip32::{AddressType, ChildNumber, ExtendedKeyAttrs, ExtendedPrivateKey, Language, Mnemonic, SecretKey, SecretKeyExt};
use karlsen_wallet_keys::derivation::gen0::{PubkeyDerivationManagerV0, WalletDerivationManagerV0};

/// Upper bound for a single derivation request (keeps the UI responsive).
pub const MAX_LEGACY_DERIVATION_COUNT: u32 = 10_000;

#[derive(Debug, Clone)]
pub struct LegacyAddress {
    pub address_type: u32,
    pub index: u32,
    pub address: Address,
}

fn account_key(mnemonic: &str, account_index: u64) -> Result<(SecretKey, ExtendedKeyAttrs)> {
    let words = mnemonic.split_whitespace().collect::<Vec<_>>().join(" ");
    let mnemonic = Mnemonic::new(words.as_str(), Language::English)?;
    let seed = mnemonic.to_seed("");
    let master = ExtendedPrivateKey::<SecretKey>::new(seed)?;
    // m/44'/972/{account}' (gen0 implementation, includes the non-standard x-only step at `972`)
    Ok(WalletDerivationManagerV0::derive_extended_key_from_master_key(master, false, account_index)?)
}

fn address_type_from(address_type: u32) -> Result<AddressType> {
    match address_type {
        0 => Ok(AddressType::Receive),
        1 => Ok(AddressType::Change),
        other => Err(format!("invalid legacy address type {other} (expected 0 = receive, 1 = change)").into()),
    }
}

/// Derives legacy addresses `start..start+count` for one address type. No private keys leave this function.
pub fn derive_legacy_addresses(
    mnemonic: &str,
    prefix: Prefix,
    account_index: u64,
    address_type: u32,
    start: u32,
    count: u32,
) -> Result<Vec<LegacyAddress>> {
    if count == 0 || count > MAX_LEGACY_DERIVATION_COUNT {
        return Err(format!("legacy derivation count must be 1..={MAX_LEGACY_DERIVATION_COUNT}").into());
    }
    let end = start.checked_add(count).ok_or_else(|| "legacy derivation range overflow".to_string())?;

    let (key, attrs) = account_key(mnemonic, account_index)?;
    let manager = WalletDerivationManagerV0::create_pubkey_manager(&key, address_type_from(address_type)?, &attrs)?;
    let keys = manager.derive_pubkey_range(start..end)?;

    let mut out = Vec::with_capacity(keys.len());
    for (offset, key) in keys.iter().enumerate() {
        let address = PubkeyDerivationManagerV0::create_address(key, prefix, false)?;
        out.push(LegacyAddress { address_type, index: start + offset as u32, address });
    }
    Ok(out)
}

/// Derives private keys for the given indexes of one address type.
///
/// Every key is self-checked: its public key must equal the public key produced by the
/// gen0 public derivation for the same index. On any mismatch an error is returned and
/// no keys are returned at all.
pub fn derive_legacy_private_keys(
    mnemonic: &str,
    prefix: Prefix,
    account_index: u64,
    address_type: u32,
    indexes: &[u32],
) -> Result<Vec<(LegacyAddress, SecretKey)>> {
    if indexes.is_empty() || indexes.len() > MAX_LEGACY_DERIVATION_COUNT as usize {
        return Err(format!("legacy private key request must contain 1..={MAX_LEGACY_DERIVATION_COUNT} indexes").into());
    }

    let (key, attrs) = account_key(mnemonic, account_index)?;
    let type_number = address_type_from(address_type)?.index();
    let manager = WalletDerivationManagerV0::create_pubkey_manager(&key, address_type_from(address_type)?, &attrs)?;
    // .../{type}'
    let (type_key, type_attrs) = WalletDerivationManagerV0::derive_private_key(&key, &attrs, ChildNumber::new(type_number, true)?)?;

    let mut out = Vec::with_capacity(indexes.len());
    for &index in indexes {
        // .../{index}'
        let (child, _) = WalletDerivationManagerV0::derive_private_key(&type_key, &type_attrs, ChildNumber::new(index, true)?)?;
        let expected = manager.derive_pubkey(index)?;
        if child.get_public_key() != expected {
            return Err(format!("legacy key derivation self-check failed at type {address_type} index {index}").into());
        }
        let address = PubkeyDerivationManagerV0::create_address(&expected, prefix, false)?;
        out.push((LegacyAddress { address_type, index, address }, child));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Standard public BIP39 test vector. Holds no value we care about.
    const TEST_MNEMONIC: &str =
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

    #[test]
    fn private_keys_match_public_derivation() {
        let indexes: Vec<u32> = (0..20).collect();
        for address_type in [0u32, 1u32] {
            let public = derive_legacy_addresses(TEST_MNEMONIC, Prefix::Mainnet, 0, address_type, 0, 20).unwrap();
            let private = derive_legacy_private_keys(TEST_MNEMONIC, Prefix::Mainnet, 0, address_type, &indexes).unwrap();
            assert_eq!(public.len(), private.len());
            for (p, (k, _)) in public.iter().zip(private.iter()) {
                assert_eq!(p.index, k.index);
                assert_eq!(p.address, k.address, "address mismatch at type {address_type} index {}", p.index);
            }
        }
    }

    #[test]
    fn rejects_invalid_input() {
        assert!(derive_legacy_addresses(TEST_MNEMONIC, Prefix::Mainnet, 0, 2, 0, 5).is_err());
        assert!(derive_legacy_addresses(TEST_MNEMONIC, Prefix::Mainnet, 0, 0, 0, 0).is_err());
        assert!(derive_legacy_addresses("not a valid mnemonic", Prefix::Mainnet, 0, 0, 0, 5).is_err());
        assert!(derive_legacy_private_keys(TEST_MNEMONIC, Prefix::Mainnet, 0, 0, &[]).is_err());
    }
}
