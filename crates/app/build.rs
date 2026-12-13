fn main() {
    println!("cargo:rerun-if-changed=../../assets/logo/xn-monitor.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let icon = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/logo/xn-monitor.ico");
        let mut res = winres::WindowsResource::new();
        res.set_icon(icon.to_str().expect("icon path"));
        res.compile().expect("embed application icon");
    }
}
