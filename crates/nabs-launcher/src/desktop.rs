//! What the launcher asks of the desktop: the browser, a shortcut and the certificates of
//! this account's browsers. Programs are started directly, never through a shell.

use std::{
    io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// Name of the application for desktops and package formats.
pub const APP_ID: &str = "org.notbs.Launcher";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserSetup {
    Done,
    /// The program that writes the browsers' certificate stores is not installed.
    #[cfg_attr(windows, allow(dead_code, reason = "Windows brings its own"))]
    NoTool,
    Failed,
}

/// Replaced in tests of the windows.
pub trait Desktop: Send + Sync {
    /// Open an https address in the default browser.
    fn open_url(&self, url: &str) -> io::Result<()>;
    /// Show a directory in the file manager.
    fn open_directory(&self, path: &Path) -> io::Result<()>;
    fn create_shortcut(&self) -> io::Result<()>;
    /// Make the browsers of this account accept the certificate authority in `file` for
    /// websites. The person asked for it and, on Windows, confirms it once more.
    fn trust_in_browsers(&self, file: &Path, name: &str) -> BrowserSetup;
}

pub struct Native;

impl Desktop for Native {
    fn open_url(&self, url: &str) -> io::Result<()> {
        if !url.starts_with("https://") {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        open::that_detached(url)
    }

    fn open_directory(&self, path: &Path) -> io::Result<()> {
        if !path.is_dir() {
            return Err(io::ErrorKind::NotFound.into());
        }
        open::that_detached(path)
    }

    fn create_shortcut(&self) -> io::Result<()> {
        shortcut::create()
    }

    fn trust_in_browsers(&self, file: &Path, name: &str) -> BrowserSetup {
        trust::add(file, name)
    }
}

/// The program people start: the AppImage, not the copy it mounts.
fn program() -> io::Result<PathBuf> {
    match std::env::var_os("APPIMAGE") {
        Some(path) if cfg!(target_os = "linux") => Ok(path.into()),
        _ => std::env::current_exe(),
    }
}

/// Run a program without a window and tell whether it succeeded.
fn succeeds(command: &mut Command) -> io::Result<bool> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
}

#[cfg(not(windows))]
mod shortcut {
    use std::{fs, io, path::Path};

    use super::{APP_ID, program};

    const ICON: &[u8] = include_bytes!("../assets/icon.png");

    /// An entry in the application menu and, where there is a desktop folder, an icon on it.
    pub fn create() -> io::Result<()> {
        let dirs = directories::BaseDirs::new().ok_or(io::ErrorKind::NotFound)?;
        let entry = entry(&program()?)?;
        let icons = dirs.data_dir().join("icons/hicolor/256x256/apps");
        fs::create_dir_all(&icons)?;
        fs::write(icons.join(format!("{APP_ID}.png")), ICON)?;
        let menu = dirs.data_dir().join("applications");
        fs::create_dir_all(&menu)?;
        write(&menu, &entry)?;
        if let Some(desktop) = directories::UserDirs::new()
            .and_then(|dirs| dirs.desktop_dir().map(Path::to_path_buf))
            .filter(|dir| dir.is_dir())
        {
            write(&desktop, &entry)?;
        }
        Ok(())
    }

    fn write(dir: &Path, entry: &str) -> io::Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let file = dir.join(format!("{APP_ID}.desktop"));
        fs::write(&file, entry)?;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755))
    }

    fn entry(program: &Path) -> io::Result<String> {
        let program = program
            .to_str()
            .filter(|path| !path.contains(['\n', '\r']))
            .ok_or(io::ErrorKind::InvalidInput)?;
        // The Desktop Entry Specification: a quoted argument escapes these characters, the
        // value escapes the backslashes again, and % starts a field code.
        let mut quoted = String::new();
        for character in program.chars() {
            match character {
                '"' | '`' | '$' => quoted.extend(["\\\\", character.encode_utf8(&mut [0; 4])]),
                '\\' => quoted.push_str("\\\\\\\\"),
                '%' => quoted.push_str("%%"),
                other => quoted.push(other),
            }
        }
        Ok(format!(
            "[Desktop Entry]\nType=Application\nName=Not Another Business System\n\
             Comment=Open, connect and install Not Another Business System\n\
             Comment[de]=Not Another Business System öffnen, verbinden und installieren\n\
             Exec=\"{quoted}\"\nIcon={APP_ID}\nTerminal=false\nCategories=Office;Finance;\n\
             StartupWMClass={APP_ID}\n"
        ))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_program_path_is_quoted() {
            let entry = entry(Path::new(r#"/home/a b/$x/50%/"n"\l"#)).unwrap();
            assert!(
                entry.contains(r#"Exec="/home/a b/\\$x/50%%/\\"n\\"\\\\l""#),
                "{entry}"
            );
            assert!(super::entry(Path::new("/a\nExec=b")).is_err());
        }
    }
}

#[cfg(windows)]
mod shortcut {
    use std::{io, path::Path, process::Command};

    use super::{program, succeeds};

    /// The script is fixed; the paths reach it as environment variables, never as code.
    const SCRIPT: &str = "$ErrorActionPreference='Stop';\
        $link=(New-Object -ComObject WScript.Shell).CreateShortcut($env:NABS_LINK);\
        $link.TargetPath=$env:NABS_PROGRAM;$link.Save()";

    pub fn create() -> io::Result<()> {
        let dirs = directories::UserDirs::new().ok_or(io::ErrorKind::NotFound)?;
        let desktop = dirs.desktop_dir().ok_or(io::ErrorKind::NotFound)?;
        link(
            &desktop.join("Not Another Business System.lnk"),
            &program()?,
        )
    }

    fn link(link: &Path, program: &Path) -> io::Result<()> {
        let created = succeeds(
            Command::new("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
                .env("NABS_LINK", link)
                .env("NABS_PROGRAM", program),
        )?;
        created
            .then_some(())
            .ok_or_else(|| io::Error::other("the shortcut was not created"))
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn a_shortcut_is_created_also_with_umlauts_in_the_path() {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("Büro ' \u{20ac}.lnk");
            super::link(&path, &std::env::current_exe().unwrap()).unwrap();
            assert!(path.is_file());
        }
    }
}

#[cfg(windows)]
mod trust {
    use std::{path::Path, process::Command};

    use super::{BrowserSetup, succeeds};

    /// The certificate store of this account, which Edge, Chrome and Firefox read. Windows
    /// shows the certificate and asks; no administrator is needed.
    pub fn add(file: &Path, _name: &str) -> BrowserSetup {
        match succeeds(
            Command::new("certutil.exe")
                .args(["-user", "-addstore", "Root"])
                .arg(file),
        ) {
            Ok(true) => BrowserSetup::Done,
            _ => BrowserSetup::Failed,
        }
    }
}

#[cfg(not(windows))]
mod trust {
    use std::{
        fs, io,
        path::{Path, PathBuf},
        process::Command,
    };

    use super::{BrowserSetup, succeeds};

    /// The certificate stores of Chromium browsers and of every Firefox profile.
    pub fn add(file: &Path, name: &str) -> BrowserSetup {
        let Some(home) = directories::BaseDirs::new().map(|dirs| dirs.home_dir().to_path_buf())
        else {
            return BrowserSetup::Failed;
        };
        add_in(&home, file, name)
    }

    fn add_in(home: &Path, file: &Path, name: &str) -> BrowserSetup {
        let mut stores = firefox(home);
        let chromium = [".pki/nssdb", ".local/share/pki/nssdb"].map(|path| home.join(path));
        let known: Vec<_> = chromium
            .iter()
            .filter(|dir| dir.join("cert9.db").is_file())
            .cloned()
            .collect();
        if known.is_empty() {
            stores.push(chromium[0].clone());
        } else {
            stores.extend(known);
        }
        for store in stores {
            match add_to(&store, file, name) {
                Ok(true) => {}
                Ok(false) => return BrowserSetup::Failed,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    return BrowserSetup::NoTool;
                }
                Err(_) => return BrowserSetup::Failed,
            }
        }
        BrowserSetup::Done
    }

    fn add_to(store: &Path, file: &Path, name: &str) -> io::Result<bool> {
        let database = format!("sql:{}", store.display());
        if !store.join("cert9.db").is_file() {
            // Before anything is created: without the program this must not leave a folder.
            Command::new("certutil").arg("-H").output()?;
            fs::create_dir_all(store)?;
            if !succeeds(Command::new("certutil").args([
                "-N",
                "--empty-password",
                "-d",
                &database,
            ]))? {
                return Ok(false);
            }
        }
        // "C": an authority for websites only, not for mail or programs.
        succeeds(
            Command::new("certutil")
                .args(["-A", "-d", &database, "-t", "C,,", "-n", name, "-i"])
                .arg(file),
        )
    }

    fn firefox(home: &Path) -> Vec<PathBuf> {
        [
            ".mozilla/firefox",
            ".config/mozilla/firefox",
            "snap/firefox/common/.mozilla/firefox",
            ".var/app/org.mozilla.firefox/.mozilla/firefox",
        ]
        .iter()
        .filter_map(|dir| fs::read_dir(home.join(dir)).ok())
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|profile| profile.join("cert9.db").is_file())
        .collect()
    }

    #[cfg(test)]
    mod tests {
        use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, IsCa, KeyPair};

        use super::*;

        #[test]
        fn browsers_accept_the_authority_for_websites_only() {
            if Command::new("certutil").arg("-H").output().is_err() {
                eprintln!("skipped: certutil is not installed");
                return;
            }
            let home = tempfile::tempdir().unwrap();
            let mut params = CertificateParams::default();
            params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
            let authority =
                CertifiedIssuer::self_signed(params, KeyPair::generate().unwrap()).unwrap();
            let file = home.path().join("server.crt");
            fs::write(&file, authority.der()).unwrap();
            let profile = home.path().join(".mozilla/firefox/abc.default");
            for _ in 0..2 {
                // The second time with a Firefox profile, and again with the same certificate.
                assert_eq!(add_in(home.path(), &file, "NABS test"), BrowserSetup::Done);
                fs::create_dir_all(&profile).unwrap();
                fs::copy(
                    home.path().join(".pki/nssdb/cert9.db"),
                    profile.join("cert9.db"),
                )
                .unwrap();
                fs::copy(
                    home.path().join(".pki/nssdb/key4.db"),
                    profile.join("key4.db"),
                )
                .unwrap();
            }
            for store in [&home.path().join(".pki/nssdb"), &profile] {
                let list = Command::new("certutil")
                    .args(["-L", "-d", &format!("sql:{}", store.display())])
                    .output()
                    .unwrap();
                let list = String::from_utf8(list.stdout).unwrap();
                assert!(
                    list.lines()
                        .any(|line| line.starts_with("NABS test")
                            && line.trim_end().ends_with("C,,")),
                    "{list}"
                );
            }
        }
    }
}
