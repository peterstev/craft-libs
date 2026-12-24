//! Build and load the example, or open a selected guide file or folder.

#[path = "../fixtures/example.rs"]
mod fixture;

use std::error::Error;
use std::path::{Path, PathBuf};

use cap_std::{ambient_authority, fs::Dir};

fn main() -> Result<(), Box<dyn Error>> {
    let temporary;
    let (folder, manifest) = if let Some(path) = std::env::args_os().nth(1).map(PathBuf::from) {
        if path.is_dir() {
            (Dir::open_ambient_dir(path, ambient_authority())?, "style-guide.json".into())
        } else {
            let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
            let name = path.file_name().ok_or("expected a guide filename")?.to_os_string();
            (Dir::open_ambient_dir(parent, ambient_authority())?, name)
        }
    } else {
        temporary = tempfile::tempdir()?;
        let folder = Dir::open_ambient_dir(temporary.path(), ambient_authority())?;
        folder.write("style-guide.json", fixture::MANIFEST)?;
        folder.write("house.thmx", fixture::house_theme()?)?;
        (folder, "style-guide.json".into())
    };
    let guide = craft_style_guide::load(folder.open(manifest)?, |name| folder.open(name))?;
    println!("{}", guide.name);
    if let Some(file) = &guide.theme_file {
        println!("Theme: {file}");
    }
    println!("Major font: {}", guide.theme.fonts.major.latin);
    println!("Minor font: {}", guide.theme.fonts.minor.latin);
    for (name, style) in &guide.styles {
        println!("{name}: page {:?} pt, slide {:?} pt", style.page.as_ref().map(|s| s.size_pt), style.slide.as_ref().map(|s| s.size_pt));
    }
    Ok(())
}
