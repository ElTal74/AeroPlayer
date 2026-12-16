//! Matriz de entrada/salida real. Ejercita el visor y la misma cola de
//! conversión que usa la ventana, con directorios aislados por combinación.
use aero_player::{
    document,
    jobs::{self, Job, Progress},
};
use anyhow::{Context, Result};
use std::fs;

async fn roundtrip(
    input: &str,
    output: &str,
    width: u32,
    height: u32,
    gray: bool,
    alpha: bool,
) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join(format!("Ilustración n.º 1 — 図.{input}"));
    let pixels = image::RgbaImage::from_fn(width, height, |x, y| {
        let r = (x * 19 + 34) as u8;
        let b = (y * 33 + 12) as u8;
        image::Rgba([
            r,
            if gray { r } else { 125 },
            if gray { r } else { b },
            if alpha && x % 2 == 0 { 0 } else { 255 },
        ])
    });
    let mut image = image::DynamicImage::ImageRgba8(pixels);
    if gray {
        image = image.grayscale()
    }
    if input == "jpg" || (!alpha && !gray) {
        image = image::DynamicImage::ImageRgb8(image.into_rgb8())
    }
    if input == "ico" || input == "gif" {
        image = image::DynamicImage::ImageRgba8(image.into_rgba8())
    }
    if input == "tiff" && gray {
        image = image::DynamicImage::ImageLuma8(image.into_luma8())
    }
    image.save(&path)?;
    let source = fs::read(&path)?;
    let first = document::read(&path)?.pixels.context("imagen de origen")?;
    let job = Job::Convert(path.clone(), output.to_uppercase(), None);
    let result = jobs::run(job, dir.path().to_owned(), Progress::default()).await?;
    let second = document::read(&result)?
        .pixels
        .context("imagen exportada")?;
    assert_eq!(second.dimensions(), (width, height));
    if matches!(output, "png" | "webp") {
        assert_eq!(first, second)
    }
    if output == "jpg" {
        assert!(second.pixels().all(|pixel| pixel[3] == 255))
    }
    assert_ne!(path, result);
    assert_eq!(fs::read(&path)?, source);
    assert_eq!(fs::read_dir(dir.path())?.count(), 2);
    Ok(())
}
macro_rules! cases{
   ($src:literal,$dst:expr,$($id:ident:$w:literal,$h:literal,$gray:literal,$a:literal);*)=>{
       $(#[tokio::test] async fn $id()->Result<()>{roundtrip($src,$dst,$w,$h,$gray,$a).await})*
   }
}
macro_rules! outputs{
   ($src:literal, $($dst:ident),*)=>{$(mod $dst{
      use super::*;
      const FMT:&str=stringify!($dst);
      sizes!($src);
   })*}
}
macro_rules! sizes{
   ($src:literal)=>{cases!($src,FMT,
     pixel:1,1,false,false;
     fila:37,1,false,true;
     columna:1,29,true,false;
     cuadrada:24,24,false,false;
     vertical:18,45,false,true;
     apaisada:48,26,true,false;
     impar:31,37,false,false;
     panoramica:123,12,false,true;
     miniatura:16,16,true,false
   );}
}
macro_rules! inputs{
    ($($src:ident:$ext:literal),*)=>{$(mod $src{use super::*;outputs!($ext,png,jpg,gif,webp,bmp);})*}
}
inputs!(png:"png",jpeg:"jpg",gif:"gif",webp:"webp",bmp:"bmp",tiff:"tiff",ico:"ico");
