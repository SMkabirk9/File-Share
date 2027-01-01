//! Small pictures of photos and videos, so that a folder of thousands opens quickly.
//! Made once, then kept in a folder of their own.
use crate::{api::{self, At}, config::now, fsx::Loc, server::{err, Caller, Res}, N};
use axum::{extract::{Query, State}, http::header, response::IntoResponse, Extension};
use sha2::{Digest, Sha256};
use std::path::Path;

const SIDE: u32 = 320;
const KEEP: u64 = 200 << 20;

pub async fn get(State(n): State<N>, Extension(c): Extension<Caller>, Query(a): Query<At>) -> Res {
    api::gate(&n, &c)?;
    let turn = n.thumbs.acquire().await.map_err(|_| err(500, "io"))?;
    let m = n.clone();
    let b = tokio::task::spawn_blocking(move || -> Res<Vec<u8>> {
        let (l, _) = api::locate(&m, &c, &a.root, &a.path)?;
        let e = l.stat()?;
        let id = match &l { Loc::Disk { full, .. } => full.display().to_string(), Loc::Ext { uri, rel, .. } => format!("{uri}\n{rel}") };
        let dir = m.dir.join("thumbs");
        let f = dir.join(hex::encode(&Sha256::digest(format!("{id}\n{}\n{}", e.size, e.mtime))[..16]));
        if let Ok(b) = std::fs::read(&f) { return if b.is_empty() { Err(err(404, "no_thumb")) } else { Ok(b) }; }
        let b = make(&l, &e.name, e.size).unwrap_or_default();
        let _ = std::fs::create_dir_all(&dir);
        // An empty note spares the next visitor the same vain try.
        let _ = std::fs::write(&f, &b);
        if rand::random::<u8>() < 3 { tidy(&dir); }
        if b.is_empty() { Err(err(404, "no_thumb")) } else { Ok(b) }
    }).await.map_err(|_| err(500, "io"))??;
    drop(turn);
    Ok(([(header::CONTENT_TYPE, "image/jpeg"), (header::CACHE_CONTROL, "private, max-age=86400")], b).into_response())
}

fn make(l: &Loc, name: &str, size: u64) -> Option<Vec<u8>> {
    #[cfg(windows)]
    if let Loc::Disk { full, .. } = l { if let Some(b) = system(full) { return Some(b); } }
    if let Loc::Ext { x, uri, rel } = l { if let Some(b) = x.thumb(uri, rel) { return Some(b); } }
    let kind = mime_guess::from_path(name).first_or_octet_stream();
    if kind.type_() != "image" || size > 60 << 20 { return None; }
    picture(std::io::BufReader::new(l.open().ok()?))
}

fn picture(f: impl std::io::BufRead + std::io::Seek) -> Option<Vec<u8>> {
    use image::{DynamicImage, ImageDecoder, ImageReader};
    let mut r = ImageReader::new(f).with_guessed_format().ok()?;
    let mut lim = image::Limits::default();
    lim.max_alloc = Some(400 << 20);
    r.limits(lim);
    let mut d = r.into_decoder().ok()?;
    let o = d.orientation().ok()?;
    let mut i = DynamicImage::from_decoder(d).ok()?;
    i = i.thumbnail(SIDE, SIDE);
    i.apply_orientation(o);
    jpeg(i)
}

fn jpeg(i: image::DynamicImage) -> Option<Vec<u8>> {
    // Transparent parts become white, as on paper.
    let i = i.to_rgba8();
    let mut o = image::RgbImage::new(i.width(), i.height());
    for (x, y, p) in i.enumerate_pixels() { let a = p[3] as u32; o.put_pixel(x, y, image::Rgb([0, 1, 2].map(|c| ((p[c] as u32 * a + 255 * (255 - a)) / 255) as u8))); }
    let mut b = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, 78).encode_image(&o).ok()?;
    Some(b)
}

fn tidy(dir: &Path) {
    let mut v: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| { let m = e.metadata().ok()?; Some((crate::fsx::mtime(&m), m.len(), e.path())) }).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    let (mut sum, at) = (0, now());
    for (t, s, p) in v { sum += s + 512; if sum > KEEP || t + 90 * 86400 < at { let _ = std::fs::remove_file(p); } }
}

/// What Explorer itself shows, videos included.
#[cfg(windows)]
fn system(p: &Path) -> Option<Vec<u8>> {
    use windows::{core::HSTRING, Win32::{Foundation::SIZE, Graphics::Gdi::*, System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED}, UI::Shell::*}};
    unsafe {
        let own = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let r = (|| {
            let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(crate::fsx::plain(p)), None).ok()?;
            let h = f.GetImage(SIZE { cx: SIDE as i32, cy: SIDE as i32 }, SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK).ok()?;
            let mut m = BITMAP::default();
            let out = (|| {
                if GetObjectW(HGDIOBJ(h.0), std::mem::size_of::<BITMAP>() as i32, Some(&mut m as *mut _ as *mut _)) == 0 { return None; }
                let (w, t) = (m.bmWidth, m.bmHeight.abs());
                if w <= 0 || t <= 0 || w > 4096 || t > 4096 { return None; }
                let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -t, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
                let mut b = vec![0u8; (w * t * 4) as usize];
                let dc = GetDC(None);
                let k = GetDIBits(dc, h, 0, t as u32, Some(b.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
                ReleaseDC(None, dc);
                if k == 0 { return None; }
                // Some makers leave the see-through channel empty although the picture is solid.
                let solid = b.chunks(4).all(|p| p[3] == 0);
                for p in b.chunks_mut(4) { p.swap(0, 2); if solid { p[3] = 255; } else if p[3] > 0 && p[3] < 255 { for c in 0..3 { p[c] = ((p[c] as u32 * 255 / p[3] as u32).min(255)) as u8; } } }
                Some(image::DynamicImage::ImageRgba8(image::RgbaImage::from_raw(w as u32, t as u32, b)?).thumbnail(SIDE, SIDE))
            })();
            let _ = DeleteObject(HGDIOBJ(h.0));
            jpeg(out?)
        })();
        if own { CoUninitialize(); }
        r
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn small_and_upright() {
        let mut b = std::io::Cursor::new(vec![]);
        image::DynamicImage::new_rgb8(4000, 3000).write_to(&mut b, image::ImageFormat::Png).unwrap();
        b.set_position(0);
        let i = image::load_from_memory(&super::picture(b).unwrap()).unwrap();
        assert_eq!((i.width(), i.height()), (320, 240));
    }
}
