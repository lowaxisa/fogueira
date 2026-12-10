//! Embute o ícone do executável Windows (recurso RT_ICON) via `winresource`.
//! O `.ico` é **gerado** pelo `build.ps1` da raiz a partir do mesmo desenho
//! procedural de `fire_icon` (`src/main.rs`) — se ele não existir, o build
//! segue sem ícone embutido (só avisa). Em alvos não-Windows, nada acontece.

use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=icon.ico");

    let target = std::env::var("TARGET").unwrap_or_default();
    if !target.contains("windows") {
        return;
    }
    let icon = Path::new(env!("CARGO_MANIFEST_DIR")).join("icon.ico");
    if !icon.exists() {
        println!("cargo:warning=crates/gui/icon.ico ausente — rode ./build.ps1 para gerar");
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon(icon.to_str().unwrap_or_default());
    if let Err(err) = resource.compile() {
        println!("cargo:warning=falha ao embutir o ícone: {err}");
    }
}
