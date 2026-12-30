//! The windows as people use them, with a synthetic network and desktop.

use std::{io, path::Path, sync::Mutex, time::Duration};

use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};

use super::*;

/// Servers that answer: trusted by everyone, with an own certificate, or with a problem.
#[derive(Default)]
struct FakeNetwork {
    public: Vec<&'static str>,
    private: Vec<(&'static str, &'static [u8])>,
    broken: Vec<(&'static str, NetworkError)>,
}

impl Network for FakeNetwork {
    fn check(
        &self,
        address: &Address,
        certificate: Option<&Certificate>,
    ) -> Result<Found, NetworkError> {
        let found = Found {
            release: None,
            maintenance: false,
        };
        let host = address.host();
        if let Some((_, error)) = self.broken.iter().find(|(name, _)| *name == host) {
            return Err(*error);
        }
        if self.public.contains(&host) {
            return Ok(found);
        }
        match self.private.iter().find(|(name, _)| *name == host) {
            Some((_, der)) if certificate.is_some_and(|c| c.der() == *der) => Ok(found),
            Some(_) => Err(NetworkError::Untrusted),
            None => Err(NetworkError::NameNotFound),
        }
    }

    fn presented(&self, address: &Address) -> Result<Certificate, NetworkError> {
        self.private
            .iter()
            .find(|(name, _)| *name == address.host())
            .map(|(_, der)| Certificate::new(der.to_vec()))
            .ok_or(NetworkError::NoAnswer)
    }
}

#[derive(Default)]
struct FakeDesktop {
    opened: Mutex<Vec<String>>,
    trusted: Mutex<Vec<String>>,
}

impl Desktop for FakeDesktop {
    fn open_url(&self, url: &str) -> io::Result<()> {
        self.opened.lock().unwrap().push(url.into());
        Ok(())
    }

    fn create_shortcut(&self) -> io::Result<()> {
        Ok(())
    }

    fn trust_in_browsers(&self, _: &Path, name: &str) -> BrowserSetup {
        self.trusted.lock().unwrap().push(name.into());
        BrowserSetup::Done
    }
}

struct Computer {
    settings: tempfile::TempDir,
    network: Arc<FakeNetwork>,
    desktop: Arc<FakeDesktop>,
}

impl Computer {
    fn new(network: FakeNetwork) -> Self {
        Self {
            settings: tempfile::tempdir().unwrap(),
            network: Arc::new(network),
            desktop: Arc::default(),
        }
    }

    /// Start the launcher as the person does; settings stay between starts.
    fn start(&self, language: Language) -> Harness<'static, App> {
        let store = Store::at(self.settings.path());
        let (network, desktop) = (self.network.clone(), self.desktop.clone());
        Harness::builder()
            .with_size([640.0, 1000.0])
            .build_eframe(move |context| {
                App::new(&context.egui_ctx, store, network, desktop, language)
            })
    }
}

/// Run until the text shows; background threads need a moment.
fn wait_for(window: &mut Harness<'_, App>, text: &str) {
    for _ in 0..200 {
        window.run_steps(2);
        if window.query_all_by_label_contains(text).next().is_some() {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("{text:?} did not show: {:?}", window.root());
}

/// The button or field with this label, not the text next to it.
fn control<'a>(window: &'a Harness<'_, App>, label: &'a str) -> egui_kittest::Node<'a> {
    window
        .query_all_by_label(label)
        .find(|node| node.accesskit_node().role() != egui::Role::Label)
        .unwrap_or_else(|| panic!("no {label:?} to click"))
}

fn click(window: &mut Harness<'_, App>, label: &str) {
    control(window, label).click();
    window.run_steps(3);
}

fn connect_to(window: &mut Harness<'_, App>, address: &str) {
    control(window, "Address of the server").focus();
    window.run_steps(2);
    control(window, "Address of the server").type_text(address);
    window.run_steps(2);
    click(window, "Connect");
}

#[test]
fn the_first_start_offers_three_choices_and_installs_nothing() {
    let computer = Computer::new(FakeNetwork::default());
    let mut window = computer.start(Language::English);
    window.run_steps(2);
    for choice in [
        "Install a new server",
        "Connect to an existing server",
        "Try the demo",
    ] {
        assert!(
            window.query_all_by_label(choice).next().is_some(),
            "{choice}"
        );
    }
    click(&mut window, "Try the demo");
    assert_eq!(*computer.desktop.opened.lock().unwrap(), [DEMO]);
    assert_eq!(std::fs::read_dir(&computer.settings).unwrap().count(), 0);
}

#[test]
fn german_is_kept_for_the_next_start() {
    let computer = Computer::new(FakeNetwork::default());
    let mut window = computer.start(Language::English);
    window.run_steps(2);
    click(&mut window, "Deutsch");
    assert!(
        window
            .query_all_by_label("Neuen Server installieren")
            .next()
            .is_some()
    );
    let mut window = computer.start(Language::English);
    window.run_steps(2);
    assert!(
        window
            .query_all_by_label("Demo ausprobieren")
            .next()
            .is_some()
    );
}

#[test]
fn a_returning_person_opens_the_server_with_one_click() {
    let computer = Computer::new(FakeNetwork {
        public: vec!["nabs.example.com"],
        ..FakeNetwork::default()
    });
    let mut window = computer.start(Language::English);
    window.run_steps(2);
    click(&mut window, "Connect to an existing server");
    connect_to(&mut window, "https://nabs.example.com/orders");
    wait_for(&mut window, "Ready");

    let mut window = computer.start(Language::English);
    wait_for(&mut window, "Ready");
    click(&mut window, "Open");
    assert_eq!(
        *computer.desktop.opened.lock().unwrap(),
        ["https://nabs.example.com"]
    );
}

#[test]
fn an_unknown_certificate_needs_the_persons_confirmation() {
    let computer = Computer::new(FakeNetwork {
        private: vec![("nabs-shop.local", b"synthetic")],
        ..FakeNetwork::default()
    });
    let code = Certificate::new(b"synthetic".to_vec()).security_code();
    let mut window = computer.start(Language::English);
    window.run_steps(2);
    click(&mut window, "Connect to an existing server");
    connect_to(&mut window, "nabs-shop.local");
    wait_for(&mut window, &code);
    // Cancelling remembers nothing.
    click(&mut window, "Cancel");
    assert!(window.state().config.servers.is_empty());
    click(&mut window, "Connect");
    wait_for(&mut window, &code);
    click(&mut window, "The codes match");
    wait_for(&mut window, "Ready");

    // After a restart the server is still trusted, and only this one.
    let mut window = computer.start(Language::English);
    wait_for(&mut window, "Ready");
    click(&mut window, "Prepare the browser");
    wait_for(&mut window, "Restart the browser");
    assert!(computer.desktop.trusted.lock().unwrap()[0].ends_with("nabs-shop.local"));
    window.run_steps(2);
    assert!(
        window
            .query_all_by_label("Prepare the browser")
            .next()
            .is_none()
    );
}

#[test]
fn a_changed_certificate_is_not_taken_silently() {
    let mut computer = Computer::new(FakeNetwork {
        private: vec![("nabs-shop.local", b"first")],
        ..FakeNetwork::default()
    });
    let mut window = computer.start(Language::English);
    window.run_steps(2);
    click(&mut window, "Connect to an existing server");
    connect_to(&mut window, "nabs-shop.local");
    wait_for(&mut window, "The codes match");
    click(&mut window, "The codes match");
    wait_for(&mut window, "Ready");

    computer.network = Arc::new(FakeNetwork {
        private: vec![("nabs-shop.local", b"second")],
        ..FakeNetwork::default()
    });
    let mut window = computer.start(Language::English);
    wait_for(&mut window, "has changed");
    click(&mut window, "Compare the security code");
    let code = Certificate::new(b"second".to_vec()).security_code();
    wait_for(&mut window, &code);
}

#[test]
fn problems_are_explained_and_nothing_is_saved() {
    let computer = Computer::new(FakeNetwork {
        broken: vec![
            ("off.example.com", NetworkError::NoAnswer),
            ("old.example.com", NetworkError::Expired),
            ("other.example.com", NetworkError::WrongName),
            ("router.example.com", NetworkError::NotNabs),
        ],
        ..FakeNetwork::default()
    });
    for (address, message) in [
        ("http://nabs.example.com", "must start with https"),
        ("admin:secret@nabs.example.com", "Leave out the user name"),
        ("nabs example", "not a valid address"),
        ("off.example.com", "does not answer"),
        ("old.example.com", "has expired"),
        ("other.example.com", "does not belong"),
        ("router.example.com", "not Not Another Business System"),
        ("missing.example.com", "cannot find the name"),
    ] {
        let mut window = computer.start(Language::English);
        window.run_steps(2);
        click(&mut window, "Connect to an existing server");
        connect_to(&mut window, address);
        wait_for(&mut window, message);
        assert!(window.state().config.servers.is_empty(), "{address}");
    }
}

#[test]
fn several_servers_with_one_default() {
    let computer = Computer::new(FakeNetwork {
        public: vec!["one.example.com", "two.example.com"],
        ..FakeNetwork::default()
    });
    let mut window = computer.start(Language::English);
    window.run_steps(2);
    click(&mut window, "Connect to an existing server");
    connect_to(&mut window, "one.example.com");
    wait_for(&mut window, "Ready");
    click(&mut window, "Add a server");
    connect_to(&mut window, "two.example.com");
    wait_for(&mut window, "Other servers");
    click(&mut window, "Use as default");

    let mut window = computer.start(Language::English);
    wait_for(&mut window, "Ready");
    let config = &window.state().config;
    assert_eq!(config.servers.len(), 2);
    assert_eq!(
        config.default_server().unwrap().address.host(),
        "two.example.com"
    );
    // Removing asks first and touches only this computer's list.
    click(&mut window, "Remove");
    assert_eq!(window.state().config.servers.len(), 2);
    click(&mut window, "Remove");
    assert_eq!(window.state().config.servers.len(), 1);
}
