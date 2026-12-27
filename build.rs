use slint_build::{CompilerConfiguration, EmbedResourcesKind};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = CompilerConfiguration::new()
        .with_style("fluent-dark".into())
        .embed_resources(EmbedResourcesKind::EmbedFiles);
    slint_build::compile_with_config("ui/app.slint", config)?;

    println!("cargo::rerun-if-changed=assets/icon.ico");
    winresource::WindowsResource::new()
        .set_icon("assets/icon.ico")
        .set("ProductName", "ASRock RGB")
        .set("FileDescription", "ASRock RGB")
        .compile()?;
    Ok(())
}
