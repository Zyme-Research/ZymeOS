//! Smoke test for the packaging loop: if this runs inside Zyme OS and names a GPU,
//! the path from source to .deb to installed binary to graphics stack works.

fn main() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()));

    println!("zyme-hello {}", env!("CARGO_PKG_VERSION"));
    if adapters.is_empty() {
        println!("  no adapters found");
    }
    for adapter in adapters {
        let info = adapter.get_info();
        println!("  {:?} · {} · {:?} · {}", info.backend, info.name, info.device_type, info.driver_info);
    }
}
