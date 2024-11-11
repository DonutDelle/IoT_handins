use rsa::{traits::{PrivateKeyParts, PublicKeyParts}, BigUint};
use color_eyre::eyre::Result;
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BasicPadding;

impl BasicPadding {
    pub fn decrypt(
        priv_key: &rsa::RsaPrivateKey,
        ciphertext: &[u8],
    ) -> Result<Vec<u8>> {
        let int = BigUint::from_bytes_le(&ciphertext);
        Ok(int.modpow(priv_key.d(), priv_key.n()).to_bytes_le())
    }

    pub fn encrypt(
        pub_key: &rsa::RsaPublicKey,
        msg: &[u8],
    ) -> Result<Vec<u8>> {
        let int = BigUint::from_bytes_le(&msg);
        Ok(int.modpow(pub_key.e(), pub_key.n()).to_bytes_le())
    }
}