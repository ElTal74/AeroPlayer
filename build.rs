use std::{env, error::Error, fs, path::PathBuf};
fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("Missing OUT_DIR")?);
    let im = image::RgbaImage::from_fn(128, 128, |x, y| {
        let x = (x as f32 - 63.5).abs() / 5.33;
        let y = y as f32 / 5.33;
        let ink = (3.0..20.5).contains(&y)
            && ((x < (y - 2.) * 0.52 && x > (y - 9.) * 0.52) || x < (y - 15.) * 0.52);
        if ink {
            image::Rgba([248, 248, 249, 255])
        } else if (x - 7.).max(0.).hypot(((y - 12.).abs() - 7.).max(0.)) < 5. {
            image::Rgba([12, 12, 15, 255])
        } else {
            image::Rgba([0; 4])
        }
    });
    fs::write(out.join("icon.rgba"), im.as_raw())?;
    if env::var("CARGO_CFG_TARGET_OS")? == "windows" {
        let path = out.join("aero.ico");
        im.save(&path)?;
        let rc = out.join("app.rc");
        fs::write(
            &rc,
            format!(
                r#"1 ICON "{}"
1 VERSIONINFO
FILEVERSION 2,0,0,3
PRODUCTVERSION 2,0,0,3
FILEFLAGS 0x2L
FILEOS 0x40004L
FILETYPE 0x1L
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "CompanyName", "David Seva Gonzalvez (ElTal74)"
   VALUE "FileDescription", "AERO Player"
   VALUE "FileVersion", "2.0.0-alpha.3"
   VALUE "LegalCopyright", "Copyright 2026 David Seva Gonzalvez"
   VALUE "ProductName", "AERO Player"
   VALUE "ProductVersion", "2.0.0-alpha.3"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x0409, 1200
 END
END
"#,
                path.display().to_string().replace('\\', "/")
            ),
        )?;
        embed_resource::compile(rc, embed_resource::NONE).manifest_optional()?;
    }
    Ok(())
}
