//! Icon, name and version of the Windows program.

fn main() {
    println!("cargo::rerun-if-changed=assets/icon.ico");
    #[cfg(windows)]
    {
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon("assets/icon.ico")
            .set("ProductName", "Not Another Business System")
            .set("FileDescription", "Not Another Business System Launcher")
            .set("LegalCopyright", "Apache-2.0");
        if let Err(error) = resource.compile() {
            println!("cargo::error=cannot add the icon: {error}");
        }
    }
}
