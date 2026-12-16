//! スクショの画像(/shot/<名前>)。Python 版 webapp.py の shot。
//! 既定は縮小した JPEG(1280×720 に収め、data_dir/thumbs にキャッシュ。元画像より古ければ作り直す)、?full=1 は元の画像。
//! 名前は screenshots/ の中を再帰で探し、同じ名前の最初のファイルを使う(Python の rglob と同じ。順は名前の順)。

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;
use image::codecs::jpeg::JpegEncoder;
use image::DynamicImage;
use sha1::{Digest, Sha1};

use crate::router::{internal_error, Ctx, Request, Response};
use crate::web::arg;

/// 縮小画像の大きさの上限(PIL の thumbnail と同じく、これより大きいものだけ縮める)。
const THUMB_W: u32 = 1280;
const THUMB_H: u32 = 720;
const THUMB_QUALITY: u8 = 85;

/// スクショの応答。見つからなければ 404。シンボリックリンクと、screenshots の外を指すものは出さない。
pub fn respond(ctx: &Ctx, req: &Request, name: &str) -> Response {
    let root = ctx.data_dir.join("screenshots");
    let Some(path) = find(&root, name).filter(|p| is_inside(p, &root)) else {
        return Response::text(404, "Not Found".to_string());
    };
    let served = if arg(req, "full").is_empty() {
        thumbnail(&ctx.data_dir.join("thumbs"), &root, &path).and_then(|thumb| Ok((mime_of(&thumb), fs::read(thumb)?)))
    } else {
        fs::read(&path).map(|bytes| (mime_of(&path), bytes)).map_err(Into::into)
    };
    match served {
        Ok((content_type, bytes)) => Response::bytes(content_type, bytes),
        Err(e) => internal_error(ctx.lang, &e),
    }
}

/// dir の中を再帰で探し、名前が一致する最初の通常のファイルを返す。先にそのフォルダの直下、後で下のフォルダ(名前の順)。
/// シンボリックリンクはファイルとしても、フォルダとしても辿らない。
fn find(dir: &Path, name: &str) -> Option<PathBuf> {
    let mut entries: Vec<fs::DirEntry> = fs::read_dir(dir).ok()?.filter_map(Result::ok).collect();
    entries.sort_by_key(|e| e.file_name());
    let file = entries
        .iter()
        .map(|e| e.path())
        .find(|p| is_regular_file(p) && p.file_name().is_some_and(|n| n == name));
    if file.is_some() {
        return file;
    }
    entries
        .iter()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .find_map(|e| find(&e.path(), name))
}

/// リンクでない通常のファイルか(symlink_metadata は、リンクの先ではなくリンク自体を見る)。
fn is_regular_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_file())
}

/// 正規化したパスが、正規化した screenshots の中にあるか(リンクの先が外なら false)。
fn is_inside(path: &Path, root: &Path) -> bool {
    match (fs::canonicalize(path), fs::canonicalize(root)) {
        (Ok(p), Ok(r)) => p.starts_with(r),
        _ => false,
    }
}

/// 縮小画像の名前: {stem}-{screenshots/ からの相対パスの sha1 の先頭 8 桁}.jpg。同じ stem の別のフォルダのファイルが混ざらないように。
fn thumb_name(root: &Path, src: &Path) -> String {
    let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    let rel = src.strip_prefix(root).unwrap_or(src);
    let digest = hex::encode(Sha1::digest(rel.to_string_lossy().as_bytes()));
    format!("{stem}-{}.jpg", &digest[..8])
}

/// 縮小画像の場所を返す。無いか元画像より古ければ作る(Python 版の shot と同じ)。
fn thumbnail(thumb_dir: &Path, root: &Path, src: &Path) -> Result<PathBuf> {
    let thumb = thumb_dir.join(thumb_name(root, src));
    if is_fresh(&thumb, src) {
        return Ok(thumb);
    }
    fs::create_dir_all(thumb_dir)?;
    let mut img = DynamicImage::ImageRgb8(image::open(src)?.to_rgb8());
    if img.width() > THUMB_W || img.height() > THUMB_H {
        img = img.thumbnail(THUMB_W, THUMB_H);
    }
    let mut buf = Vec::new();
    img.write_with_encoder(JpegEncoder::new_with_quality(&mut buf, THUMB_QUALITY))?;
    fs::write(&thumb, buf)?;
    Ok(thumb)
}

/// 縮小画像があり、元画像より新しいか(同じ時刻なら新しいとみなす。Python の st_mtime の比べ方)。
fn is_fresh(thumb: &Path, src: &Path) -> bool {
    let mtime = |p: &Path| fs::metadata(p).and_then(|m| m.modified()).ok();
    match (mtime(thumb), mtime(src)) {
        (Some(t), Some(s)) => t >= s,
        _ => false,
    }
}

/// 拡張子から Content-Type(Python の send_file が使う mimetypes と同じ主な形)。
fn mime_of(path: &Path) -> &'static str {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mime_follows_the_extension() {
        assert_eq!(mime_of(Path::new("a/b.PNG")), "image/png");
        assert_eq!(mime_of(Path::new("x.jpeg")), "image/jpeg");
        assert_eq!(mime_of(Path::new("x")), "application/octet-stream");
    }

    #[test]
    fn find_takes_the_first_file_with_that_name() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("b")).unwrap();
        fs::create_dir_all(dir.path().join("a")).unwrap();
        fs::write(dir.path().join("a/x.png"), b"1").unwrap();
        fs::write(dir.path().join("b/x.png"), b"2").unwrap();
        assert_eq!(find(dir.path(), "x.png"), Some(dir.path().join("a/x.png")));
        assert_eq!(find(dir.path(), "none.png"), None);
        assert_eq!(find(dir.path(), "a"), None, "フォルダは対象にしない");
    }
}
