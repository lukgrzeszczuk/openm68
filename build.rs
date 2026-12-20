fn main() {
    #[cfg(feature = "gui")]
    build_gui();
}

#[cfg(feature = "gui")]
fn build_gui() {
    // Unit tests run on Linux without the window or Windows resources.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let config = slint_build::CompilerConfiguration::new().with_style("fluent".into());
    slint_build::compile_with_config("ui/main.slint", config).expect("could not compile the window");

    println!("cargo:rerun-if-changed=assets/icon.ico");
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon("assets/icon.ico");
    resource.set("ProductName", "OpenM68");
    resource.set("FileDescription", "OpenM68 (unofficial)");
    resource.compile().expect("could not add the icon");
}
