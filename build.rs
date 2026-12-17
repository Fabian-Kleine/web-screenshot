//! The UI lives in web/ (React + swiftcn) and is embedded as one HTML file.

use std::path::Path;

fn main() {
    let ui = Path::new("web/dist/index.html");
    println!("cargo:rerun-if-changed={}", ui.display());
    if !ui.exists() {
        panic!(
            "\n\nThe UI has not been built yet ({} is missing). Run:\n\n    cd web\n    pnpm install\n    pnpm build\n\nthen build again.\n",
            ui.display()
        );
    }

    // Icon and version info for the Windows executable.
    println!("cargo:rerun-if-changed=assets/icon.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico").set("FileDescription", "Web Screenshot").set("ProductName", "Web Screenshot");
        res.compile().expect("failed to embed the Windows icon");
    }
}
