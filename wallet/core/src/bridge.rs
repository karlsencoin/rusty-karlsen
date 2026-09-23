//!
//! wKLS bridge support (Karlsen -> Solana deposit intents).
//!
//! A bridge deposit is a normal Karlsen payment to the bridge vault plus an
//! off-chain *intent* that binds that payment to a Solana destination. The
//! intent is a canonical text message signed (Schnorr, personal-message hash)
//! with the private key of an input address of the final vault transaction,
//! so the bridge daemon can prove that the signer controlled the deposited
//! funds.
//!
//! The same module is meant to be used by the bridge daemon to rebuild and
//! verify intents, which keeps the wire format in a single place.
//!

use crate::imports::*;
use crate::message::{sign_message, verify_message, PersonalMessage, SignMessageOptions};
use secp256k1::XOnlyPublicKey;
use std::collections::BTreeMap;

/// Domain separation prefix of every bridge intent message.
pub const BRIDGE_INTENT_PREFIX: &str = "Karlsen Bridge Intent v1\n";

/// Deposit intent fields. Serialized as canonical JSON (keys sorted
/// alphabetically, no whitespace, amounts as decimal strings) after
/// [`BRIDGE_INTENT_PREFIX`].
#[derive(Clone, Debug, Serialize, Deserialize, BorshSerialize, BorshDeserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeDepositIntent {
    /// Karlsen network id, e.g. `mainnet`.
    pub network_id: String,
    /// Id of the final Karlsen transaction paying the vault (hex).
    pub karlsen_tx_id: String,
    /// Bridge vault address that received the deposit.
    pub vault_address: String,
    /// Deposited amount in sompi (1 KLS = 100_000_000 sompi).
    pub amount_sompi: u64,
    /// Solana wallet (base58 public key) that should receive wKLS.
    pub solana_destination: String,
    /// Unix time in milliseconds when the intent was created.
    pub timestamp_ms: u64,
}

impl BridgeDepositIntent {
    /// Canonical message that is signed and verified.
    pub fn to_message(&self) -> String {
        let mut map: BTreeMap<&str, serde_json::Value> = BTreeMap::new();
        map.insert("amountSompi", serde_json::Value::String(self.amount_sompi.to_string()));
        map.insert("karlsenTxId", serde_json::Value::String(self.karlsen_tx_id.clone()));
        map.insert("networkId", serde_json::Value::String(self.network_id.clone()));
        map.insert("solanaDestination", serde_json::Value::String(self.solana_destination.clone()));
        map.insert("timestampMs", serde_json::Value::String(self.timestamp_ms.to_string()));
        map.insert("vaultAddress", serde_json::Value::String(self.vault_address.clone()));
        // BTreeMap iterates in key order; serde_json emits no whitespace.
        let json = serde_json::to_string(&map).expect("canonical intent serialization cannot fail");
        format!("{BRIDGE_INTENT_PREFIX}{json}")
    }
}

/// Verifies an intent signature produced by [`sign_with_account_address`].
pub fn verify_deposit_intent(intent: &BridgeDepositIntent, signature: &[u8], public_key: &XOnlyPublicKey) -> Result<()> {
    let message = intent.to_message();
    verify_message(&PersonalMessage(&message), &signature.to_vec(), public_key)
        .map_err(|err| Error::Custom(format!("invalid bridge intent signature: {err}")))
}

/// Returns `true` if `value` is a base58 string decoding to exactly 32 bytes
/// (the size of a Solana public key).
pub fn is_valid_solana_address(value: &str) -> bool {
    const ALPHABET: &[u8; 58] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
    if value.len() < 32 || value.len() > 44 {
        return false;
    }
    // Big-endian base58 decode into a byte vector.
    let mut bytes: Vec<u8> = Vec::with_capacity(32);
    for c in value.bytes() {
        let Some(digit) = ALPHABET.iter().position(|&a| a == c) else {
            return false;
        };
        let mut carry = digit as u32;
        for byte in bytes.iter_mut().rev() {
            carry += (*byte as u32) * 58;
            *byte = (carry & 0xff) as u8;
            carry >>= 8;
        }
        while carry > 0 {
            bytes.insert(0, (carry & 0xff) as u8);
            carry >>= 8;
        }
    }
    let leading_zeros = value.bytes().take_while(|&c| c == b'1').count();
    leading_zeros + bytes.len() == 32
}

/// Signs `message` with the private key of `address`, which must belong to
/// `account`. The private key never leaves this function and is zeroized
/// after use. Returns the Schnorr signature and the x-only public key.
pub async fn sign_with_account_address(
    account: Arc<dyn Account>,
    wallet_secret: Secret,
    payment_secret: Option<Secret>,
    address: &Address,
    message: &str,
    no_aux_rand: bool,
) -> Result<(Vec<u8>, XOnlyPublicKey)> {
    if account.clone().as_derivation_capable().is_err() {
        return Err(Error::Custom("message signing is only supported for derivation-capable (bip32) accounts".to_string()));
    }

    let keydata = account.prv_key_data(wallet_secret).await?;
    let keys = account.clone().create_address_private_keys(&keydata, &payment_secret, &[address])?;
    let (_, secret_key) =
        keys.into_iter().next().ok_or_else(|| Error::Custom(format!("address {address} does not belong to this account")))?;

    let mut private_key = secret_key.secret_bytes();
    let signature = sign_message(&PersonalMessage(message), &private_key, &SignMessageOptions { no_aux_rand })
        .map_err(|err| Error::Custom(format!("message signing failed: {err}")));
    private_key.zeroize();

    let (public_key, _) = secret_key.x_only_public_key(secp256k1::SECP256K1);
    Ok((signature?, public_key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solana_address_validation() {
        // System program id (32 zero bytes) and a typical wallet key.
        assert!(is_valid_solana_address("11111111111111111111111111111111"));
        assert!(is_valid_solana_address("9WzDXwBbmkg8ZTbNMqUxvQRAyrZzDsGYdLVL9zYtAWWM"));
        assert!(!is_valid_solana_address("karlsen:qz0000"));
        assert!(!is_valid_solana_address("0OIl0OIl0OIl0OIl0OIl0OIl0OIl0OIl"));
        assert!(!is_valid_solana_address("1111"));
    }

    #[test]
    fn intent_message_is_canonical() {
        let intent = BridgeDepositIntent {
            network_id: "mainnet".into(),
            karlsen_tx_id: "ab".repeat(32),
            vault_address: "karlsen:pvault".into(),
            amount_sompi: 150_000_000,
            solana_destination: "9WzDXwBbmkg8ZTbNMqUxvQRAyrZzDsGYdLVL9zYtAWWM".into(),
            timestamp_ms: 1_758_560_000_000,
        };
        let message = intent.to_message();
        assert!(message.starts_with(BRIDGE_INTENT_PREFIX));
        let json = &message[BRIDGE_INTENT_PREFIX.len()..];
        assert!(!json.contains(' '));
        let keys: Vec<&str> = ["amountSompi", "karlsenTxId", "networkId", "solanaDestination", "timestampMs", "vaultAddress"].to_vec();
        let positions: Vec<usize> = keys.iter().map(|k| json.find(k).unwrap()).collect();
        assert!(positions.windows(2).all(|w| w[0] < w[1]), "keys must be sorted");
    }

    #[test]
    fn intent_sign_and_verify_roundtrip() {
        let private_key = [7u8; 32];
        let intent = BridgeDepositIntent {
            network_id: "mainnet".into(),
            karlsen_tx_id: "cd".repeat(32),
            vault_address: "karlsen:pvault".into(),
            amount_sompi: 1,
            solana_destination: "11111111111111111111111111111111".into(),
            timestamp_ms: 1,
        };
        let signature =
            sign_message(&PersonalMessage(&intent.to_message()), &private_key, &SignMessageOptions { no_aux_rand: false }).unwrap();
        let keypair = secp256k1::Keypair::from_seckey_slice(secp256k1::SECP256K1, &private_key).unwrap();
        let (public_key, _) = keypair.x_only_public_key();
        assert!(verify_deposit_intent(&intent, &signature, &public_key).is_ok());

        let mut tampered = intent.clone();
        tampered.solana_destination = "9WzDXwBbmkg8ZTbNMqUxvQRAyrZzDsGYdLVL9zYtAWWM".into();
        assert!(verify_deposit_intent(&tampered, &signature, &public_key).is_err());
    }
}
