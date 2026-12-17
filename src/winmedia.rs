//! Windows codecs and PDF rasterization, called on blocking workers only.
use anyhow::{Context, Result, ensure};
use std::path::Path;
use windows::{
    Data::Pdf::{PdfDocument, PdfPageRenderOptions},
    Graphics::Imaging::*,
    Media::Ocr::OcrEngine,
    Storage::{StorageFile, Streams::InMemoryRandomAccessStream},
    Win32::System::WinRT::*,
    core::HSTRING,
};
struct Apartment;
impl Apartment {
    fn start() -> Result<Self> {
        unsafe {
            RoInitialize(RO_INIT_MULTITHREADED)?;
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() }
    }
}
fn decoder(path: &Path, index: u32) -> Result<(BitmapDecoder, u32)> {
    let absolute = std::path::absolute(path)?;
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(absolute.as_os_str()))?.join()?;
    if crate::model::ext(path) != "pdf" {
        let stream = file.OpenReadAsync()?.join()?;
        return Ok((
            BitmapDecoder::CreateAsync(&stream)?
                .join()
                .context("Instala el códec de imagen de Windows para este formato")?,
            1,
        ));
    }
    let pdf = PdfDocument::LoadFromFileAsync(&file)?
        .join()
        .context("PDF no válido o protegido")?;
    let count = pdf.PageCount()?;
    ensure!(index < count, "Página no disponible");
    let page = pdf.GetPage(index)?;
    let size = page.Size()?;
    ensure!(
        size.Width > 0. && size.Height > 0. && size.Width.is_finite() && size.Height.is_finite(),
        "Tamaño de página no válido"
    );
    let scale = 2048. / size.Width.max(size.Height);
    let options = PdfPageRenderOptions::new()?;
    options.SetDestinationWidth((size.Width * scale).max(1.) as u32)?;
    options.SetDestinationHeight((size.Height * scale).max(1.) as u32)?;
    let stream = InMemoryRandomAccessStream::new()?;
    page.RenderWithOptionsToStreamAsync(&stream, &options)?
        .join()?;
    page.Close()?;
    stream.Seek(0)?;
    Ok((BitmapDecoder::CreateAsync(&stream)?.join()?, count))
}
pub fn pixels(path: &Path, index: u32) -> Result<(image::RgbaImage, u32)> {
    let _apartment = Apartment::start()?;
    let (reader, count) = decoder(path, index)?;
    let (w, h) = (reader.OrientedPixelWidth()?, reader.OrientedPixelHeight()?);
    ensure!(
        w as u64 * h as u64 <= 50_000_000,
        "La imagen supera los 50 megapíxeles"
    );
    let data = reader
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Rgba8,
            BitmapAlphaMode::Straight,
            &BitmapTransform::new()?,
            ExifOrientationMode::RespectExifOrientation,
            ColorManagementMode::ColorManageToSRgb,
        )?
        .join()?
        .DetachPixelData()?;
    Ok((
        image::RgbaImage::from_raw(w, h, data.to_vec()).context("Datos de imagen no válidos")?,
        count,
    ))
}
pub fn recognize(path: &Path, index: u32) -> Result<String> {
    let _apartment = Apartment::start()?;
    let (reader, _) = decoder(path, index)?;
    let max = OcrEngine::MaxImageDimension()?;
    ensure!(
        reader.PixelWidth()? <= max && reader.PixelHeight()? <= max,
        "La imagen supera el tamaño máximo de OCR"
    );
    let bitmap = reader
        .GetSoftwareBitmapConvertedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied)?
        .join()?;
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()
        .context("El OCR no está disponible en este equipo o idioma")?;
    let lines = engine.RecognizeAsync(&bitmap)?.join()?.Lines()?;
    let mut text = String::new();
    for i in 0..lines.Size()? {
        text.push_str(&lines.GetAt(i)?.Text()?.to_string());
        text.push('\n');
    }
    ensure!(
        !text.trim().is_empty(),
        "No se reconoció texto en esta página"
    );
    Ok(text)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn read_pdf() -> Result<()> {
        use std::fmt::Write;
        let mut pdf = String::from("%PDF-1.4\n");
        let mut index = String::from("xref\n0 6\n0000000000 65535 f \n");
        let content = "BT /F1 24 Tf 30 130 Td (AERO PLAYER) Tj ET";
        for (i,obj) in [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
            &format!("<< /Length {} >>\nstream\n{content}\nendstream",content.len()),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"
        ].iter().enumerate(){
            writeln!(index,"{:010} 00000 n ",pdf.len())?;
            writeln!(pdf,"{} 0 obj\n{}\nendobj",i+1,obj)?;
        }
        let offset = pdf.len();
        writeln!(
            pdf,
            "{index}trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{offset}\n%%EOF"
        )?;
        let temp = tempfile::tempdir()?;
        let p = temp.path().join("prueba.pdf");
        std::fs::write(&p, pdf)?;
        let (image, count) = pixels(&p, 0)?;
        assert_eq!(count, 1);
        assert!(image.pixels().any(|v| v[0] < 50));
        assert!(pixels(&p, 1).is_err());
        if let Ok(text) = recognize(&p, 0) {
            println!("OCR {text}");
            assert!(text.to_uppercase().contains("AERO"));
        }
        Ok(())
    }
}
