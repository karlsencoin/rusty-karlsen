//!
//! WASM bindings for legacy (gen0, m/44'/972/...) key derivation.
//! Used by the web wallet to find and sweep funds left on legacy addresses.
//! All logic lives in `crate::legacy`; this module only converts types.
//!

use crate::imports::*;
use crate::legacy::{derive_legacy_addresses, derive_legacy_private_keys};
use js_sys::{Array, Object, Reflect};
use karlsen_addresses::Prefix;
use karlsen_consensus_core::network::NetworkId;
use std::str::FromStr;

/// Legacy wallets only ever used account 0.
const LEGACY_ACCOUNT_INDEX: u64 = 0;

fn prefix_from_network_id(network_id: &str) -> Result<Prefix> {
    let id = NetworkId::from_str(network_id).map_err(|err| format!("invalid network id '{network_id}': {err}"))?;
    Ok(Prefix::from(id))
}

fn set(obj: &Object, key: &str, value: &JsValue) {
    // Setting a property on a plain object cannot fail.
    let _ = Reflect::set(obj, &JsValue::from_str(key), value);
}

fn legacy_path(address_type: u32, index: u32) -> String {
    format!("m/44'/972/{LEGACY_ACCOUNT_INDEX}'/{address_type}'/{index}'")
}

/// Derives legacy addresses `start..start+count` for one address type (0 = receive, 1 = change).
/// Returns `[{ type, index, path, address }]`. Never returns private keys.
#[wasm_bindgen(js_name = "deriveLegacyAddresses")]
pub fn js_derive_legacy_addresses(mnemonic: String, network_id: String, address_type: u32, start: u32, count: u32) -> Result<Array> {
    let prefix = prefix_from_network_id(&network_id)?;
    let list = derive_legacy_addresses(&mnemonic, prefix, LEGACY_ACCOUNT_INDEX, address_type, start, count)?;
    let out = Array::new();
    for item in list {
        let obj = Object::new();
        set(&obj, "type", &JsValue::from(item.address_type));
        set(&obj, "index", &JsValue::from(item.index));
        set(&obj, "path", &JsValue::from_str(&legacy_path(item.address_type, item.index)));
        set(&obj, "address", &JsValue::from_str(&item.address.to_string()));
        out.push(&obj);
    }
    Ok(out)
}

/// Derives self-checked private keys for specific legacy indexes of one address type.
/// Returns `[{ type, index, path, address, privateKey }]` where `privateKey` is hex.
/// Fails without returning any key if a self-check fails.
#[wasm_bindgen(js_name = "deriveLegacyPrivateKeys")]
pub fn js_derive_legacy_private_keys(mnemonic: String, network_id: String, address_type: u32, indexes: Vec<u32>) -> Result<Array> {
    let prefix = prefix_from_network_id(&network_id)?;
    let list = derive_legacy_private_keys(&mnemonic, prefix, LEGACY_ACCOUNT_INDEX, address_type, &indexes)?;
    let out = Array::new();
    for (item, secret) in list {
        let obj = Object::new();
        set(&obj, "type", &JsValue::from(item.address_type));
        set(&obj, "index", &JsValue::from(item.index));
        set(&obj, "path", &JsValue::from_str(&legacy_path(item.address_type, item.index)));
        set(&obj, "address", &JsValue::from_str(&item.address.to_string()));
        set(&obj, "privateKey", &JsValue::from_str(&secret.display_secret().to_string()));
        out.push(&obj);
    }
    Ok(out)
}
