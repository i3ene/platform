//! The server on this computer. Everything is done by `nabsctl`, the command-line program
//! of Not Another Business System: the launcher starts it, follows it and explains what it
//! says. No deployment logic lives here.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

use rustls::pki_types::{CertificateDer, pem::PemObject};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::{address::Address, certificate::Certificate, network};

const DOWNLOAD: &str =
    "https://github.com/notbs-org/platform/releases/download/nabsctl-latest/nabsctl";
const MAX_DOWNLOAD: u64 = 200 * 1024 * 1024;
/// The first nabsctl with the commands used here.
const MIN_VERSION: (u32, u32) = (0, 8);
/// How much of the last operation's output the details show.
const SHOWN_LOG: u64 = 16 * 1024;

/// What `nabsctl` answers when something does not work: a stable code and a sentence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub code: String,
    pub message: String,
}

impl Failure {
    pub fn new(code: &str, message: impl ToString) -> Self {
        Self {
            code: code.into(),
            message: message.to_string(),
        }
    }
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::new("launcher_io", error)
    }
}

/// What the person chooses for a new server.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub directory: PathBuf,
    pub host: String,
    pub port: u16,
    /// Other computers in the network may open it; otherwise only this one.
    pub network: bool,
    /// The launcher on other computers finds it without typing its address.
    #[serde(default)]
    pub announce: bool,
    pub demo_data: bool,
}

impl Settings {
    /// Private by default: a name that always means this computer.
    pub fn suggested(home: &Path) -> Self {
        Self {
            directory: home.join("nabs"),
            host: Self::host(false),
            port: 443,
            network: false,
            announce: false,
            demo_data: false,
        }
    }

    /// A name for this computer alone, or the one under which computers in a network without
    /// a name server of its own find each other.
    pub fn host(network: bool) -> String {
        if !network {
            return "nabs.localhost".into();
        }
        let name = fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
        network_host(&name)
    }

    pub fn address(&self) -> Option<Address> {
        self.host
            .contains('.')
            .then(|| Address::new(&self.host, self.port).ok())
            .flatten()
            .filter(|address| address.host().parse::<std::net::IpAddr>().is_err())
    }
}

fn network_host(computer: &str) -> String {
    let name: String = computer
        .split('.')
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(40)
        .collect::<String>()
        .to_ascii_lowercase();
    match name.trim_matches('-') {
        "" | "localhost" => "nabs-server.local".into(),
        name => format!("{name}.local"),
    }
}

/// The steps of an installation, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    Release,
    Configuration,
    Services,
    DemoData,
    Verification,
}

/// The launcher's own directory for the program, the lock and the log of the last operation.
#[derive(Clone)]
pub struct Workshop {
    dir: PathBuf,
    /// Use this `nabsctl` instead of the published one (development and tests).
    program: Option<PathBuf>,
}

/// One operation at a time. The lock belongs to the open file, which every `nabsctl` started
/// for the operation inherits as its output: closing the launcher neither stops the
/// operation nor lets a second one start before it has ended.
pub struct Operation {
    output: File,
    log: PathBuf,
}

impl Workshop {
    pub fn user() -> Option<Self> {
        let dirs = directories::ProjectDirs::from("", "", "nabs-launcher")?;
        Some(Self::at(
            dirs.data_local_dir(),
            std::env::var_os("NABS_LAUNCHER_NABSCTL").map(PathBuf::from),
        ))
    }

    pub fn at(dir: &Path, program: Option<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            program,
        }
    }

    pub fn log(&self) -> PathBuf {
        self.dir.join("last-operation.log")
    }

    /// Begin an operation, or refuse while another one runs, also of an earlier launcher.
    pub fn begin(&self) -> Result<Operation, Failure> {
        fs::create_dir_all(&self.dir)?;
        let output = private(&self.dir.join("operation"), false)?;
        // A program that is just being started can hold a copy of the file for a moment.
        let free = (0..10).any(|attempt| {
            if attempt > 0 {
                std::thread::sleep(Duration::from_millis(50));
            }
            output.try_lock().is_ok()
        });
        if !free {
            return Err(Failure::new(
                "operation_running",
                "another operation is running",
            ));
        }
        let log = self.log();
        private(&log, true)?;
        Ok(Operation { output, log })
    }

    /// The `nabsctl` for a new installation: the published one, checked against its
    /// published SHA-256.
    pub fn newest_nabsctl(&self) -> Result<PathBuf, Failure> {
        if let Some(program) = &self.program {
            return Ok(program.clone());
        }
        let agent = network::download_agent();
        let fetch = |url: &str| {
            agent
                .get(url)
                .call()
                .and_then(|mut answer| {
                    answer
                        .body_mut()
                        .with_config()
                        .limit(MAX_DOWNLOAD)
                        .read_to_vec()
                })
                .map_err(|error| Failure::new("download_failed", error))
        };
        let expected = fetch(&format!("{DOWNLOAD}.sha256"))?;
        let program = fetch(DOWNLOAD)?;
        verify(&program, &expected)?;
        let dir = self.dir.join("bin");
        install_program(&dir, &program)?;
        let program = dir.join("nabsctl");
        if !Nabsctl::new(program.clone(), &self.dir).is_recent() {
            return Err(Failure::new(
                "nabsctl_too_old",
                "the published nabsctl is older than this launcher needs",
            ));
        }
        Ok(program)
    }

    /// The `nabsctl` that belongs to an installation, or the published one when the
    /// installation has none that knows the commands used here.
    pub fn nabsctl_of(&self, directory: &Path) -> Result<Nabsctl, Failure> {
        let own = Nabsctl::new(managed_program(directory), directory);
        if self.program.is_none() && own.is_recent() {
            return Ok(own);
        }
        Ok(Nabsctl::new(self.newest_nabsctl()?, directory))
    }
}

/// A file only this user can read.
fn private(path: &Path, empty: bool) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(empty);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

fn verify(program: &[u8], expected: &[u8]) -> Result<(), Failure> {
    let digest: String = Sha256::digest(program)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let expected = String::from_utf8_lossy(expected);
    if expected.split_whitespace().next() == Some(digest.as_str()) {
        Ok(())
    } else {
        Err(Failure::new(
            "checksum_mismatch",
            "the downloaded nabsctl does not match its published SHA-256",
        ))
    }
}

fn install_program(dir: &Path, data: &[u8]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let mut pending = tempfile::NamedTempFile::new_in(dir)?;
    pending.write_all(data)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(pending.path(), fs::Permissions::from_mode(0o755))?;
    }
    pending
        .persist(dir.join("nabsctl"))
        .map(drop)
        .map_err(|error| error.error)
}

/// Where an installation keeps its own `nabsctl`; release updates replace it there.
pub fn managed_program(directory: &Path) -> PathBuf {
    directory.join(".nabs/stack/bin/nabsctl")
}

/// `nabsctl` for one installation.
#[derive(Clone)]
pub struct Nabsctl {
    program: PathBuf,
    directory: PathBuf,
}

impl Nabsctl {
    pub fn new(program: PathBuf, directory: &Path) -> Self {
        Self {
            program,
            directory: directory.into(),
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(&self.program);
        command
            .args(["--output", "json", "--root"])
            .arg(self.directory.join(".nabs"))
            .arg("--platform-dir")
            .arg(&self.directory)
            .args(args)
            .stdin(Stdio::null());
        command
    }

    pub fn program(&self) -> &Path {
        &self.program
    }

    fn is_recent(&self) -> bool {
        self.ask(&["version"])
            .is_ok_and(|answer| recent(answer["version"].as_str().unwrap_or_default()))
    }

    /// A quick question that changes nothing. A report that comes with an exit code, such as
    /// that of `doctor`, is an answer too.
    pub fn ask(&self, args: &[&str]) -> Result<Value, Failure> {
        let output = self
            .command(args)
            .output()
            .map_err(|error| Failure::new("nabsctl_not_started", error))?;
        serde_json::from_slice(&output.stdout)
            .map_err(|_| failure(&String::from_utf8_lossy(&output.stderr)))
    }

    /// A command that changes the installation. Its messages go to the operation's log.
    pub fn run(&self, operation: &mut Operation, args: &[&str]) -> Result<Value, Failure> {
        operation.output.set_len(0)?;
        operation.output.rewind()?;
        let mut log = OpenOptions::new().append(true).open(&operation.log)?;
        writeln!(log, "$ nabsctl {}", args.join(" "))?;
        let start = log.metadata()?.len();
        let mut command = self.command(args);
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        let status = command
            .stdout(operation.output.try_clone()?)
            .stderr(log)
            .status()
            .map_err(|error| Failure::new("nabsctl_not_started", error))?;
        if !status.success() {
            let mut messages = String::new();
            let mut log = File::open(&operation.log)?;
            log.seek(io::SeekFrom::Start(start))?;
            log.read_to_string(&mut messages)?;
            return Err(failure(&messages));
        }
        operation.output.rewind()?;
        serde_json::from_reader(&operation.output)
            .map_err(|_| Failure::new("nabsctl_answer", "nabsctl gave no readable answer"))
    }

    /// Install or continue an installation: every step finds what an earlier attempt did and
    /// goes on from there. Existing data and settings are never replaced.
    pub fn install(
        &self,
        operation: &mut Operation,
        settings: &Settings,
        step: impl Fn(Step),
    ) -> Result<(), Failure> {
        step(Step::Release);
        self.run(operation, &["release", "fetch"])?;
        step(Step::Configuration);
        let port = settings.port.to_string();
        self.run(
            operation,
            &[
                "init",
                "--host",
                &settings.host,
                "--port",
                &port,
                "--listen",
                if settings.network {
                    "0.0.0.0"
                } else {
                    "127.0.0.1"
                },
            ],
        )?;
        let program = fs::read(&self.program)?;
        if let Some(dir) = managed_program(&self.directory).parent() {
            install_program(dir, &program)?;
        }
        step(Step::Services);
        self.run(
            operation,
            &["up", "--profile", "all", "--wait-timeout", "1200"],
        )?;
        if settings.demo_data {
            step(Step::DemoData);
            self.run(operation, &["demo-data"])?;
        }
        step(Step::Verification);
        Ok(())
    }

    /// The local authority of the installation, for this computer and for the security code.
    pub fn authority(&self) -> Option<Certificate> {
        CertificateDer::from_pem_file(self.directory.join(".nabs/stack/tls/ca.pem"))
            .ok()
            .map(|der| Certificate::new(der.to_vec()))
    }

    /// The first password of `admin`, read when the person asks to see it.
    pub fn first_password(&self) -> Option<String> {
        fs::read_to_string(self.directory.join(".nabs/stack/admin-password"))
            .ok()
            .map(|password| password.trim().to_owned())
    }

    pub fn backups(&self) -> PathBuf {
        self.directory.join(".nabs/backups")
    }

    /// The newest complete backup; `backup.json` is written last.
    pub fn newest_backup(&self) -> Option<PathBuf> {
        fs::read_dir(self.backups())
            .ok()?
            .filter_map(|entry| Some(entry.ok()?.path()))
            .filter(|bundle| bundle.join("backup.json").is_file())
            .max()
    }

    /// Ready and all services while a release update runs, from the public progress file.
    pub fn update_progress(&self) -> Option<(String, usize, usize)> {
        let file = self.directory.join(".nabs/stack/maintenance/progress.json");
        let progress: Value = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
        let services = progress["services"].as_object()?;
        Some((
            progress["step"].as_str()?.to_owned(),
            services.values().filter(|state| *state == "ready").count(),
            services.len(),
        ))
    }

    /// The end of the last operation's output without anything secret or personal.
    pub fn sanitized_log(&self, workshop: &Workshop) -> String {
        let mut text = String::new();
        if let Ok(mut file) = File::open(workshop.log()) {
            let length = file.metadata().map_or(0, |metadata| metadata.len());
            let _ = file.seek(io::SeekFrom::Start(length.saturating_sub(SHOWN_LOG)));
            let mut data = Vec::new();
            let _ = file.read_to_end(&mut data);
            text = String::from_utf8_lossy(&data).into_owned();
        }
        let stack = self.directory.join(".nabs/stack");
        let mut secrets: Vec<String> = self.first_password().into_iter().collect();
        secrets.extend(
            fs::read_to_string(stack.join("compose.env"))
                .unwrap_or_default()
                .lines()
                .filter_map(|line| line.split_once('='))
                .filter(|(name, _)| {
                    ["PASSWORD", "SECRET", "KEY", "TOKEN", "URI"]
                        .iter()
                        .any(|part| name.contains(part))
                })
                .map(|(_, value)| value.trim().to_owned()),
        );
        sanitize(
            &text,
            &secrets,
            directories::BaseDirs::new().map(|dirs| dirs.home_dir().to_path_buf()),
        )
    }
}

fn sanitize(text: &str, secrets: &[String], home: Option<PathBuf>) -> String {
    let mut text = text.to_owned();
    for secret in secrets.iter().filter(|secret| secret.len() >= 6) {
        text = text.replace(secret.as_str(), "•••");
    }
    if let Some(home) = home.as_deref().and_then(Path::to_str)
        && home.len() > 1
    {
        text = text.replace(home, "~");
    }
    text
}

fn recent(version: &str) -> bool {
    let mut parts = version.split('.').map(str::parse::<u32>);
    match (parts.next(), parts.next()) {
        (Some(Ok(major)), Some(Ok(minor))) => (major, minor) >= MIN_VERSION,
        _ => false,
    }
}

/// The last line of nabsctl's messages is `{"code", "message"}`.
fn failure(messages: &str) -> Failure {
    messages
        .lines()
        .rev()
        .find_map(|line| {
            let error: Value = serde_json::from_str(line).ok()?;
            Some(Failure::new(
                error["code"].as_str()?,
                error["message"].as_str()?,
            ))
        })
        .unwrap_or_else(|| {
            Failure::new(
                "nabsctl_answer",
                messages.lines().last().unwrap_or("nabsctl gave no answer"),
            )
        })
}

/// How the services are, as `nabsctl status --services` tells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Condition {
    Stopped,
    Starting,
    Running,
    Degraded,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Health {
    pub condition: Condition,
    pub ready: usize,
    pub total: usize,
    pub failed: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ServerStatus {
    pub url: String,
    pub release: Option<String>,
    pub maintenance: bool,
    pub last_backup_at: Option<String>,
    pub health: Option<Health>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Problem {
    pub code: String,
    pub message: String,
    pub blocking: bool,
    #[serde(default)]
    pub port: Option<u16>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Installation {
    pub directory: Option<PathBuf>,
}

/// What `nabsctl doctor --new-installation` finds.
#[derive(Clone, Debug, Deserialize)]
pub struct HostReport {
    pub problems: Vec<Problem>,
    pub installations: Vec<Installation>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Notes {
    pub changes: Vec<Change>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Change {
    pub text: String,
}

/// What `nabsctl release check` finds.
#[derive(Clone, Debug, Deserialize)]
pub struct Release {
    pub latest: String,
    pub update_available: bool,
    pub whats_new: Vec<Notes>,
}

pub fn read<T: serde::de::DeserializeOwned>(answer: Value) -> Result<T, Failure> {
    serde_json::from_value(answer).map_err(|error| Failure::new("nabsctl_answer", error))
}

/// The launcher must not run as root: its files and the server would belong to root.
pub fn runs_as_root() -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        fs::metadata("/proc/self").is_ok_and(|metadata| metadata.uid() == 0)
    }
    #[cfg(not(unix))]
    {
        false
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    fn script(dir: &Path, body: &str) -> PathBuf {
        let path = dir.join("nabsctl-test");
        fs::write(&path, format!("#!/bin/sh\n{body}")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[test]
    fn a_second_operation_waits_for_the_first_even_after_the_launcher_closed() {
        let dir = tempfile::tempdir().unwrap();
        let workshop = Workshop::at(dir.path(), None);
        let operation = workshop.begin().unwrap();
        assert_eq!(workshop.begin().err().unwrap().code, "operation_running");
        // The launcher ends while nabsctl still works: the program holds the lock.
        let mut child = Command::new("sleep")
            .arg("30")
            .stdout(operation.output.try_clone().unwrap())
            .spawn()
            .unwrap();
        drop(operation);
        assert_eq!(workshop.begin().err().unwrap().code, "operation_running");
        child.kill().unwrap();
        child.wait().unwrap();
        workshop.begin().unwrap();
    }

    #[test]
    fn answers_and_failures_of_nabsctl_are_read() {
        let dir = tempfile::tempdir().unwrap();
        let workshop = Workshop::at(&dir.path().join("own"), None);
        let program = script(
            dir.path(),
            "for last; do :; done\n\
             case $last in\n\
               good) echo progress >&2; echo '{\"state\":\"down\"}' ;;\n\
               bad) echo 'pulling' >&2; echo '{\"code\":\"compose_failed\",\"message\":\"no\"}' >&2; exit 9 ;;\n\
               silent) exit 3 ;;\n\
             esac\n",
        );
        let nabsctl = Nabsctl::new(program, dir.path());
        let mut operation = workshop.begin().unwrap();
        for _ in 0..2 {
            let answer = nabsctl.run(&mut operation, &["good"]).unwrap();
            assert_eq!(answer["state"], "down");
        }
        assert_eq!(
            nabsctl.run(&mut operation, &["bad"]).unwrap_err(),
            Failure::new("compose_failed", "no")
        );
        assert_eq!(nabsctl.ask(&["bad"]).unwrap_err().code, "compose_failed");
        assert_eq!(
            nabsctl.run(&mut operation, &["silent"]).unwrap_err().code,
            "nabsctl_answer"
        );
        assert!(nabsctl.sanitized_log(&workshop).contains("pulling"));
        let mode = fs::metadata(workshop.log()).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0);
        let missing = Nabsctl::new(dir.path().join("missing"), dir.path());
        assert_eq!(
            missing.ask(&["version"]).unwrap_err().code,
            "nabsctl_not_started"
        );
    }

    #[test]
    fn a_download_must_match_its_checksum() {
        let good = b"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  nabsctl\n";
        verify(b"", good).unwrap();
        assert_eq!(verify(b"x", good).unwrap_err().code, "checksum_mismatch");
        assert_eq!(verify(b"", b"").unwrap_err().code, "checksum_mismatch");
    }

    #[test]
    fn details_show_neither_secrets_nor_the_home_directory() {
        assert_eq!(
            sanitize(
                "login s3cret-value at /home/shop/nabs",
                &["s3cret-value".into(), String::new()],
                Some("/home/shop".into())
            ),
            "login ••• at ~/nabs"
        );
    }

    #[test]
    fn the_newest_complete_backup_is_found() {
        let dir = tempfile::tempdir().unwrap();
        let nabsctl = Nabsctl::new("nabsctl".into(), dir.path());
        assert_eq!(nabsctl.newest_backup(), None);
        for (name, complete) in [
            ("20261229T100000Z", true),
            ("20261230T100000Z", true),
            ("20261231T100000Z", false),
        ] {
            let bundle = nabsctl.backups().join(name);
            fs::create_dir_all(&bundle).unwrap();
            if complete {
                fs::write(bundle.join("backup.json"), "{}").unwrap();
            }
        }
        assert!(
            nabsctl
                .newest_backup()
                .unwrap()
                .ends_with("20261230T100000Z")
        );
    }

    #[test]
    fn suggestions_are_private_and_valid() {
        let mut settings = Settings::suggested(Path::new("/home/shop"));
        assert!(!settings.network && !settings.demo_data);
        assert_eq!(settings.address().unwrap().url(), "https://nabs.localhost");
        for (computer, host) in [
            ("Werkstatt-PC\n", "werkstatt-pc.local"),
            ("server.example.com", "server.local"),
            ("localhost", "nabs-server.local"),
            ("---", "nabs-server.local"),
        ] {
            assert_eq!(network_host(computer), host);
        }
        for host in ["server", "10.0.0.5", "a b.local", ""] {
            settings.host = host.into();
            assert_eq!(settings.address(), None, "{host}");
        }
        assert!(recent("0.8.0") && recent("1.0.0") && !recent("0.7.9") && !recent(""));
    }
}
