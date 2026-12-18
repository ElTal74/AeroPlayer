use std::{env, error::Error, fs, path::PathBuf};
fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    let version = env::var("CARGO_PKG_VERSION")?;
    let numbers = format!(
        "{},{},{},{}",
        env::var("CARGO_PKG_VERSION_MAJOR")?,
        env::var("CARGO_PKG_VERSION_MINOR")?,
        env::var("CARGO_PKG_VERSION_PATCH")?,
        env::var("CARGO_PKG_VERSION_PRE")?
            .rsplit('.')
            .next()
            .and_then(|n| n.parse::<u16>().ok())
            .unwrap_or_default()
    );
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("Missing OUT_DIR")?);
    // Generate display assets at build time. Keep the full masters in assets/.
    println!("cargo:rerun-if-changed=assets/covers.png");

    let sheet = image::open("assets/covers.png")?;
    for i in 0..6 {
        sheet
            .crop_imm(i % 3 * 512, i / 3 * 512, 512, 512)
            .resize_exact(336, 336, image::imageops::FilterType::Lanczos3)
            .save(out.join(format!("cover-{i}.png")))?;
    }
    // A continuous set of folded graphite ribbons. Bake the light field once.
    let mut field = image::GrayImage::new(1536, 430);
    for col in 0..field.width() {
        let x = col as f32 / 1536.;
        let fade = ((x - 0.21) * 2.65).clamp(0., 1.);
        let mut curves = Vec::new();
        for j in 0..92 {
            let t = j as f32 / 91.;
            let phase = (x * 7.9 - t * 1.52 - 1.14) + 0.6 * (t * 2.7).sin();
            let y = 0.46 + 0.44 * phase.sin() + t * 0.52 + (t * 4.85 + x * 5.2).sin() * 0.16;
            let glint = (0.5 + 0.5 * (phase * 1.26 + 2.35 * t + 0.8).cos()).powi(5);
            curves.push((y, 25. + glint * 185. + 32. * t));
        }
        for row in 0..430 {
            let v = row as f32 / 430.;
            let mut l = 4. + (1. - v) * 8.;
            for &(y, light) in &curves {
                let d = (v - y) * 430.;
                if d.abs() < 1.25 {
                    l = l.max(light * (1.25 - d.abs()).min(1.));
                } else if (0.0..64.).contains(&d) {
                    l = l.max(0.35 * light * (1. - d / 64.).powi(3));
                }
            }
            field.put_pixel(col, row, image::Luma([(l * fade) as u8]));
        }
    }
    field.save(out.join("silk.png"))?;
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
FILEVERSION {numbers}
PRODUCTVERSION {numbers}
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
   VALUE "FileVersion", "{version}"
   VALUE "LegalCopyright", "Copyright 2026 David Seva Gonzalvez"
   VALUE "ProductName", "AERO Player"
   VALUE "ProductVersion", "{version}"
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
