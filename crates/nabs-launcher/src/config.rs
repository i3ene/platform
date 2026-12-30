//! What the launcher remembers for this user: language and servers. Never a password.

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{address::Address, certificate::Certificate, server::Settings, texts::Language};

const FILE: &str = "config.json";
const CERTIFICATES: &str = "certificates";

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("this account has no home directory")]
    NoHome,
    #[error("cannot write the settings ({0})")]
    Io(#[from] io::Error),
    #[error("cannot encode the settings")]
    Encode(#[from] serde_json::Error),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Server {
    #[serde(with = "address_text")]
    pub address: Address,
    /// Fingerprint of the server's own certificate authority, once the person compared it;
    /// the certificate itself is a file next to the settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub certificate: Option<String>,
    /// The person had the certificate added to the browsers of this account.
    #[serde(default)]
    pub browser_ready: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// None follows the desktop's language.
    pub language: Option<Language>,
    pub servers: Vec<Server>,
    /// The server that opens with one click; always one of `servers`.
    #[serde(with = "optional_address_text")]
    pub default: Option<Address>,
    /// The server installed on this computer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local: Option<LocalServer>,
    /// An installation that has begun and not ended, with its settings to go on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pending: Option<Settings>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalServer {
    pub directory: PathBuf,
    #[serde(with = "address_text")]
    pub address: Address,
    /// Other computers can reach it.
    pub network: bool,
    /// Show how to sign in the first time until the person says it is done.
    #[serde(default)]
    pub first_sign_in: bool,
}

impl Config {
    /// Remember the server; the first one becomes the default.
    pub fn save_server(&mut self, server: Server) {
        if self.default.is_none() {
            self.default = Some(server.address.clone());
        }
        match self
            .servers
            .iter_mut()
            .find(|known| known.address == server.address)
        {
            Some(known) => *known = server,
            None => self.servers.push(server),
        }
    }

    pub fn remove_server(&mut self, address: &Address) {
        self.servers.retain(|server| server.address != *address);
        if self.is_local(address) {
            self.local = None;
        }
        if self.default.as_ref() == Some(address) {
            self.default = self.servers.first().map(|server| server.address.clone());
        }
    }

    pub fn is_local(&self, address: &Address) -> bool {
        self.local
            .as_ref()
            .is_some_and(|local| local.address == *address)
    }

    pub fn default_server(&self) -> Option<&Server> {
        self.default
            .as_ref()
            .and_then(|address| self.server(address))
    }

    pub fn server(&self, address: &Address) -> Option<&Server> {
        self.servers
            .iter()
            .find(|server| server.address == *address)
    }
}

/// The user's settings directory.
pub struct Store {
    dir: PathBuf,
}

impl Store {
    /// `~/.config/nabs-launcher`, or `%APPDATA%\nabs-launcher\config` on Windows.
    pub fn user() -> Result<Self, ConfigError> {
        let dirs =
            directories::ProjectDirs::from("", "", "nabs-launcher").ok_or(ConfigError::NoHome)?;
        Ok(Self::at(dirs.config_dir()))
    }

    pub fn at(dir: &Path) -> Self {
        Self { dir: dir.into() }
    }

    /// The saved settings. A damaged file is kept as `config.json.damaged` and the launcher
    /// starts with empty settings; the second value says so.
    pub fn load(&self) -> (Config, bool) {
        let path = self.dir.join(FILE);
        let Ok(data) = fs::read(&path) else {
            return (Config::default(), false);
        };
        match serde_json::from_slice(&data) {
            Ok(config) => (config, false),
            Err(_) => {
                let _ = fs::rename(&path, self.dir.join(format!("{FILE}.damaged")));
                (Config::default(), true)
            }
        }
    }

    pub fn save(&self, config: &Config) -> Result<(), ConfigError> {
        self.write(FILE, &serde_json::to_vec_pretty(config)?)
    }

    /// Where the certificate of a server is kept; browsers can import this file.
    pub fn certificate_path(&self, fingerprint: &str) -> PathBuf {
        self.dir
            .join(CERTIFICATES)
            .join(format!("{fingerprint}.crt"))
    }

    pub fn save_certificate(&self, certificate: &Certificate) -> Result<(), ConfigError> {
        let name = format!("{CERTIFICATES}/{}.crt", certificate.fingerprint());
        self.write(&name, certificate.der())
    }

    /// The certificate with this fingerprint, unless its file was changed.
    pub fn certificate(&self, fingerprint: &str) -> Option<Certificate> {
        let hex = fingerprint.len() == 64 && fingerprint.bytes().all(|b| b.is_ascii_hexdigit());
        let certificate = Certificate::new(
            hex.then(|| fs::read(self.certificate_path(fingerprint)))?
                .ok()?,
        );
        (certificate.fingerprint() == fingerprint).then_some(certificate)
    }

    /// Replace the file in one step, so that an interrupted write leaves the old one.
    fn write(&self, name: &str, data: &[u8]) -> Result<(), ConfigError> {
        let path = self.dir.join(name);
        let parent = path.parent().unwrap_or(&self.dir);
        fs::create_dir_all(parent)?;
        let mut pending = tempfile::NamedTempFile::new_in(parent)?;
        pending.write_all(data)?;
        pending.as_file().sync_all()?;
        pending.persist(&path).map_err(|error| error.error)?;
        Ok(())
    }
}

mod address_text {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    use crate::address::Address;

    pub fn serialize<S: Serializer>(address: &Address, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&address.url())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Address, D::Error> {
        Address::parse(&String::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}

mod optional_address_text {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    use crate::address::Address;

    pub fn serialize<S: Serializer>(
        address: &Option<Address>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match address {
            Some(address) => serializer.collect_str(&address.url()),
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Address>, D::Error> {
        Option::<String>::deserialize(deserializer)?
            .map(|text| Address::parse(&text).map_err(D::Error::custom))
            .transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(host: &str) -> Server {
        Server {
            address: Address::parse(host).unwrap(),
            certificate: None,
            browser_ready: false,
        }
    }

    #[test]
    fn servers_and_the_default_survive_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(&dir.path().join("new"));
        assert_eq!(store.load(), (Config::default(), false));

        let mut config = Config {
            language: Some(Language::German),
            ..Config::default()
        };
        config.save_server(server("one.example.com"));
        config.save_server(server("two.example.com:8443"));
        store.save(&config).unwrap();
        let (loaded, damaged) = store.load();
        assert!(!damaged);
        assert_eq!(loaded, config);
        assert_eq!(
            loaded.default_server().unwrap().address.host(),
            "one.example.com"
        );

        let mut config = loaded;
        config.default = Some(Address::parse("two.example.com:8443").unwrap());
        config.remove_server(&Address::parse("two.example.com:8443").unwrap());
        assert_eq!(
            config.default_server().unwrap().address.host(),
            "one.example.com"
        );
        config.remove_server(&Address::parse("one.example.com").unwrap());
        assert_eq!(config.default, None);
    }

    #[test]
    fn saving_a_known_server_again_keeps_one_entry() {
        let mut config = Config::default();
        config.save_server(server("one.example.com"));
        let mut again = server("one.example.com");
        again.browser_ready = true;
        config.save_server(again);
        assert_eq!(config.servers.len(), 1);
        assert!(config.servers[0].browser_ready);
    }

    #[test]
    fn a_damaged_file_is_kept_and_reported() {
        let dir = tempfile::tempdir().unwrap();
        for text in [
            "{",
            r#"{"servers":[{"address":"http://unsafe.example.com"}]}"#,
        ] {
            fs::write(dir.path().join(FILE), text).unwrap();
            assert_eq!(Store::at(dir.path()).load(), (Config::default(), true));
            assert_eq!(
                fs::read_to_string(dir.path().join("config.json.damaged")).unwrap(),
                text
            );
        }
    }

    #[test]
    fn settings_of_a_newer_launcher_still_load() {
        let dir = tempfile::tempdir().unwrap();
        let text = r#"{"servers":[{"address":"https://a.example.com"}],"later":1}"#;
        fs::write(dir.path().join(FILE), text).unwrap();
        let (config, damaged) = Store::at(dir.path()).load();
        assert!(!damaged);
        assert_eq!(config.servers, [server("a.example.com")]);
    }

    #[test]
    fn a_changed_certificate_file_is_not_used() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path());
        let certificate = Certificate::new(b"synthetic".to_vec());
        store.save_certificate(&certificate).unwrap();
        let fingerprint = certificate.fingerprint();
        assert_eq!(store.certificate(&fingerprint), Some(certificate));
        fs::write(store.certificate_path(&fingerprint), b"changed").unwrap();
        assert_eq!(store.certificate(&fingerprint), None);
        assert_eq!(store.certificate("../../etc/passwd"), None);
    }
}
