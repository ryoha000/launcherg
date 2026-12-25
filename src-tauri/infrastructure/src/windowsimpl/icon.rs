use super::com::ComScope;
use anyhow::{ensure, Context};
use image::RgbaImage;
use windows::{
    core::PCWSTR,
    Win32::{
        Graphics::Imaging::{
            CLSID_WICImagingFactory, GUID_WICPixelFormat32bppRGBA, IWICImagingFactory,
            WICConvertBitmapSource,
        },
        System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
        UI::{
            Shell::SHDefExtractIconW,
            WindowsAndMessaging::{DestroyIcon, HICON},
        },
    },
};

struct Icon(HICON);
impl Drop for Icon {
    fn drop(&mut self) {
        // SAFETY: SHDefExtractIconW から取得した非共有のハンドルを一度だけ解放する。
        unsafe {
            let _ = DestroyIcon(self.0);
        }
    }
}

/// ゲームを起動せず、先頭のアイコンを従来の抽出サイズで取得する。
pub(crate) fn extract(path: &str) -> anyhow::Result<RgbaImage> {
    ensure!(!path.contains('\0'), "invalid icon path");
    let wide: Vec<_> = path.encode_utf16().chain([0]).collect();

    // SAFETY: UTF-16 の終端とバッファの有効期間を保証し、COM オブジェクトと
    // ハンドルはこの関数内で破棄する。CopyPixels の行幅と領域は取得した寸法で検査する。
    let (width, height, mut pixels) = unsafe {
        let _scope = ComScope::sta()?;
        let mut handle = HICON::default();
        SHDefExtractIconW(PCWSTR(wide.as_ptr()), 0, 0, Some(&mut handle), None, 48)?;
        ensure!(!handle.is_invalid(), "no icon resource");
        let icon = Icon(handle);
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let bitmap = factory.CreateBitmapFromHICON(icon.0)?;
        let source = WICConvertBitmapSource(&GUID_WICPixelFormat32bppRGBA, &bitmap)?;
        let (mut width, mut height) = (0, 0);
        source.GetSize(&mut width, &mut height)?;
        ensure!(
            (1..=256).contains(&width) && (1..=256).contains(&height),
            "invalid icon size"
        );
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        source.CopyPixels(std::ptr::null(), width * 4, &mut pixels)?;
        (width, height, pixels)
    };
    // 既存の抽出プログラムは半透明色を一度乗算済み 8 bit に丸めて PNG に戻す。
    // 同じ丸め方に揃えて、抽出経路で輪郭の色が変わらないようにする。
    for pixel in pixels.chunks_exact_mut(4) {
        let alpha = u32::from(pixel[3]);
        if alpha == 0 {
            pixel[..3].fill(0);
        } else if alpha < 255 {
            for channel in &mut pixel[..3] {
                let premultiplied = (u32::from(*channel) * alpha + 127) / 255;
                *channel = (premultiplied * 255 / alpha) as u8;
            }
        }
    }
    RgbaImage::from_raw(width, height, pixels).context("invalid icon pixels")
}
