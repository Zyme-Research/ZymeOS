//! Smoke test for the packaging loop: if this runs inside Zyme OS and names a GPU,
//! the path from source to .deb to installed binary to graphics stack works.
//!
//! Plain `zyme-hello` prints and exits, so it works on a bare console (the ISO's
//! boot test). `zyme-hello --window` also opens a window with the same list,
//! which is how the shell's start menu launches it.

use slint::{ModelRc, SharedString, VecModel};

slint::include_modules!();

fn adapter_lines() -> Vec<String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()));
    adapters
        .iter()
        .map(|adapter| {
            let info = adapter.get_info();
            format!("{:?} · {} · {:?} · {}", info.backend, info.name, info.device_type, info.driver_info)
        })
        .collect()
}

fn main() -> Result<(), slint::PlatformError> {
    let version = format!("zyme-hello {}", env!("CARGO_PKG_VERSION"));
    let mut lines = adapter_lines();
    if lines.is_empty() {
        lines.push("no adapters found".to_owned());
    }

    println!("{version}");
    for line in &lines {
        println!("  {line}");
    }

    if !std::env::args().any(|arg| arg == "--window") {
        return Ok(());
    }

    let hello = Hello::new()?;
    // Matches the .desktop file's name, so the shell's taskbar knows the window.
    slint::set_xdg_app_id("zyme-hello")?;
    hello.set_version(version.into());
    let lines: Vec<SharedString> = lines.into_iter().map(SharedString::from).collect();
    hello.set_adapters(ModelRc::new(VecModel::from(lines)));
    hello.run()
}
