fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=../../assets/spoke.ico");
    winresource::WindowsResource::new()
        .set_icon_with_id("../../assets/spoke.ico", "1")
        .set("ProductName", "Spoke")
        .set("FileDescription", "Spoke")
        .compile()
}
