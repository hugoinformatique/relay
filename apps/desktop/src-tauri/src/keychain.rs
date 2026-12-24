//! Secrets dans le Trousseau de session, un élément par serveur.

use relay_client::failure::{Failure, Outcome};
use relay_client::secrets::Secrets;

pub struct Keychain(pub String);

#[cfg(target_os = "macos")]
impl Secrets for Keychain {
    fn get(&self, name: &str) -> Outcome<Option<String>> {
        use security_framework::passwords::get_generic_password;
        match get_generic_password(&self.0, name) {
            Ok(value) => {
                String::from_utf8(value).map(Some).map_err(|_| Failure::new("secrets_damaged"))
            }
            Err(error) if error.code() == NOT_FOUND => Ok(None),
            Err(error) => Err(failed(error)),
        }
    }

    fn set(&self, name: &str, value: &str) -> Outcome<()> {
        use security_framework::passwords::set_generic_password;
        set_generic_password(&self.0, name, value.as_bytes()).map_err(failed)
    }

    fn delete(&self, name: &str) -> Outcome<()> {
        use security_framework::passwords::delete_generic_password;
        match delete_generic_password(&self.0, name) {
            Err(error) if error.code() != NOT_FOUND => Err(failed(error)),
            _ => Ok(()),
        }
    }
}

/// `errSecItemNotFound`
#[cfg(target_os = "macos")]
const NOT_FOUND: i32 = -25300;

#[cfg(target_os = "macos")]
fn failed(error: security_framework::base::Error) -> Failure {
    Failure::with("secrets_failed", error)
}

#[cfg(not(target_os = "macos"))]
compile_error!("la coque de Relay n'existe que pour macOS dans cette version");
