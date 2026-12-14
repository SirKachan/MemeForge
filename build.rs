fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=assets/memeforge.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("assets/memeforge.ico")
        .set("ProductName", "MemeForge")
        .set("FileDescription", "MemeForge Meme Editor")
        .set("InternalName", "memeforge")
        .set("OriginalFilename", "memeforge.exe")
        .compile()?;
    Ok(())
}
