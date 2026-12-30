//! Every text of the launcher in English and German; a missing translation does not compile.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[serde(rename = "en")]
    English,
    #[serde(rename = "de")]
    German,
}

impl Language {
    /// The desktop's language; English unless it is German.
    pub fn of_desktop() -> Self {
        Self::of_locale(&sys_locale::get_locale().unwrap_or_default())
    }

    fn of_locale(locale: &str) -> Self {
        match locale.split(['-', '_', '.']).next() {
            Some(language) if language.eq_ignore_ascii_case("de") => Self::German,
            _ => Self::English,
        }
    }
}

/// `text` with `{}` replaced by `value`.
pub fn fill(text: &str, value: impl std::fmt::Display) -> String {
    text.replacen("{}", &value.to_string(), 1)
}

macro_rules! texts {
    ($($name:ident: $english:literal, $german:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Text { $($name),* }

        impl Text {
            pub fn get(self, language: Language) -> &'static str {
                match (self, language) {
                    $((Self::$name, Language::English) => $english,
                      (Self::$name, Language::German) => $german,)*
                }
            }

            #[cfg(test)]
            const ALL: &[Self] = &[$(Self::$name),*];
        }
    };
}

texts! {
    // First start
    Welcome: "Welcome", "Willkommen";
    WelcomeQuestion: "How would you like to start?", "Wie möchtest du starten?";
    Install: "Install a new server", "Neuen Server installieren";
    InstallHint: "Set up Not Another Business System on this computer.",
        "Richte Not Another Business System auf diesem Computer ein.";
    Connect: "Connect to an existing server", "Mit einem vorhandenen Server verbinden";
    ConnectHint: "Someone in your company has already set it up.",
        "In deiner Firma ist er schon eingerichtet.";
    Demo: "Try the demo", "Demo ausprobieren";
    DemoHint: "Opens in your browser. Nothing is installed.",
        "Öffnet sich im Browser. Es wird nichts installiert.";
    Back: "Back", "Zurück";
    Cancel: "Cancel", "Abbrechen";

    // Install on a computer that cannot be a server
    InstallElsewhere: "This computer cannot be the server", "Dieser Computer kann nicht der Server sein";
    InstallElsewhereDetails: "The server runs on a Linux computer with Docker: a small PC in the office, a server or a rented one. Set it up there once, then connect this computer to it.",
        "Der Server läuft auf einem Linux-Computer mit Docker: einem kleinen PC im Büro, einem Server oder einem gemieteten. Richte ihn dort einmal ein und verbinde dann diesen Computer damit.";
    InstallGuide: "Open the installation guide", "Installationsanleitung öffnen";
    InstallGuideUrl: "https://notbs.org/en/docs/install/", "https://notbs.org/de/docs/install/";

    // Connect
    ServerAddress: "Address of the server", "Adresse des Servers";
    AddressExample: "for example nabs.example.com", "zum Beispiel nabs.example.com";
    AddressHelp: "The person who installed the server knows it. It is the address you would open in the browser.",
        "Wer den Server installiert hat, kennt sie. Es ist die Adresse, die du im Browser öffnest.";
    ConnectNow: "Connect", "Verbinden";
    Checking: "Checking {} …", "{} wird geprüft …";

    // Trust
    TrustTitle: "Is this your server?", "Ist das dein Server?";
    TrustDetails: "{} uses its own certificate, which this computer does not know yet. Compare this security code with the one the launcher shows on the server, or ask the person who installed it.",
        "{} hat ein eigenes Zertifikat, das dieser Computer noch nicht kennt. Vergleiche diesen Sicherheitscode mit dem, den der Launcher auf dem Server zeigt, oder frag die Person, die ihn installiert hat.";
    SecurityCode: "Security code", "Sicherheitscode";
    TrustWarning: "If the codes differ, do not connect: another computer may be posing as your server.",
        "Sind die Codes verschieden, verbinde dich nicht: Ein anderer Computer könnte sich als dein Server ausgeben.";
    TrustConfirm: "The codes match", "Die Codes stimmen überein";

    // Home
    Open: "Open", "Öffnen";
    OpenHint: "Opens Not Another Business System in your browser.",
        "Öffnet Not Another Business System im Browser.";
    StatusChecking: "Checking …", "Wird geprüft …";
    StatusOnline: "Ready", "Bereit";
    StatusMaintenance: "Under maintenance", "Wird gerade gewartet";
    CheckAgain: "Check again", "Erneut prüfen";
    CompareAgain: "Compare the security code", "Sicherheitscode vergleichen";
    OtherServers: "Other servers", "Weitere Server";
    MakeDefault: "Use as default", "Als Standard verwenden";
    Remove: "Remove", "Entfernen";
    RemoveQuestion: "Remove {} from this list?", "{} aus dieser Liste entfernen?";
    RemoveDetails: "Only the entry on this computer goes away. The server and its data stay as they are.",
        "Nur der Eintrag auf diesem Computer verschwindet. Der Server und seine Daten bleiben, wie sie sind.";
    AddServer: "Add a server", "Server hinzufügen";
    Shortcut: "Create a shortcut", "Verknüpfung anlegen";
    ShortcutDone: "Shortcut created.", "Verknüpfung angelegt.";
    ShortcutFailed: "The shortcut could not be created.", "Die Verknüpfung konnte nicht angelegt werden.";

    // Browser certificate
    BrowserTitle: "Prepare the browser once", "Browser einmal vorbereiten";
    BrowserDetails: "Your browser does not know the certificate of this server yet and would show a warning.",
        "Dein Browser kennt das Zertifikat dieses Servers noch nicht und würde eine Warnung zeigen.";
    BrowserSetUp: "Prepare the browser", "Browser vorbereiten";
    BrowserDone: "Done. Restart the browser if it is open.", "Fertig. Starte den Browser neu, falls er offen ist.";
    BrowserNoTool: "This computer lacks the program “certutil” (package libnss3-tools). Install it and try again, or import this file in the certificate settings of your browser as an authority for websites:",
        "Auf diesem Computer fehlt das Programm „certutil“ (Paket libnss3-tools). Installiere es und versuche es noch einmal, oder importiere diese Datei in den Zertifikatseinstellungen deines Browsers als Zertifizierungsstelle für Websites:";
    BrowserFailed: "The browser could not be prepared. Import this file in the certificate settings of your browser as an authority for websites:",
        "Der Browser konnte nicht vorbereitet werden. Importiere diese Datei in den Zertifikatseinstellungen deines Browsers als Zertifizierungsstelle für Websites:";

    // Problems
    AddressEmpty: "Enter the address of the server.", "Gib die Adresse des Servers ein.";
    AddressNotHttps: "The address must start with https://.", "Die Adresse muss mit https:// beginnen.";
    AddressSignInData: "Leave out the user name and password. You sign in later in the browser.",
        "Lass Benutzername und Passwort weg. Du meldest dich später im Browser an.";
    AddressInvalid: "This is not a valid address.", "Das ist keine gültige Adresse.";
    NameNotFound: "This computer cannot find the name {}. Check the spelling and that you are in the same network.",
        "Dieser Computer findet den Namen {} nicht. Prüfe die Schreibweise und ob du im selben Netzwerk bist.";
    NoAnswer: "{} does not answer. Is the server switched on and in the same network?",
        "{} antwortet nicht. Ist der Server eingeschaltet und im selben Netzwerk?";
    Untrusted: "The certificate of {} has changed or is not known here.",
        "Das Zertifikat von {} hat sich geändert oder ist hier nicht bekannt.";
    Expired: "The certificate of {} has expired, or the clock of this computer is wrong.",
        "Das Zertifikat von {} ist abgelaufen, oder die Uhr dieses Computers geht falsch.";
    WrongName: "The certificate does not belong to {}. Use the address with which the server was installed.",
        "Das Zertifikat gehört nicht zu {}. Nimm die Adresse, mit der der Server installiert wurde.";
    BadCertificate: "The certificate of {} cannot be checked, so the launcher does not connect.",
        "Das Zertifikat von {} lässt sich nicht prüfen, deshalb verbindet sich der Launcher nicht.";
    NotReady: "{} is starting or being updated. Try again in a few minutes.",
        "{} startet gerade oder wird aktualisiert. Versuche es in ein paar Minuten noch einmal.";
    NotNabs: "Something answers at {}, but it is not Not Another Business System.",
        "Unter {} antwortet etwas, aber nicht Not Another Business System.";
    BrowserNotOpened: "The browser could not be opened. Open this address yourself:",
        "Der Browser ließ sich nicht öffnen. Öffne diese Adresse selbst:";
    SettingsDamaged: "The saved settings were damaged. The launcher kept them as config.json.damaged and started with empty ones.",
        "Die gespeicherten Einstellungen waren beschädigt. Der Launcher hat sie als config.json.damaged aufgehoben und mit leeren begonnen.";
    SettingsNotSaved: "The settings could not be saved.", "Die Einstellungen konnten nicht gespeichert werden.";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_languages_say_everything_with_the_same_gaps() {
        for text in Text::ALL {
            let (english, german) = (text.get(Language::English), text.get(Language::German));
            assert!(!english.trim().is_empty() && !german.trim().is_empty());
            assert_eq!(
                english.matches("{}").count(),
                german.matches("{}").count(),
                "{text:?}"
            );
        }
    }

    #[test]
    fn german_says_du() {
        for text in Text::ALL {
            let german = text.get(Language::German);
            for word in german.split(|c: char| !c.is_alphabetic()) {
                assert!(
                    !["Ihr", "Ihre", "Ihren", "Ihnen"].contains(&word),
                    "{german}"
                );
            }
            assert!(!german.contains(" Sie "), "{german}");
        }
    }

    #[test]
    fn german_desktops_start_in_german() {
        assert_eq!(Language::of_locale("de_DE.UTF-8"), Language::German);
        assert_eq!(Language::of_locale("de-AT"), Language::German);
        assert_eq!(Language::of_locale("en-GB"), Language::English);
        assert_eq!(Language::of_locale(""), Language::English);
    }
}
