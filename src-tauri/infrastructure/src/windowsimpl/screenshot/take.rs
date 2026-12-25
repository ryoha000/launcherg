use windows::core::{ComInterface, IInspectable, Result, HSTRING};
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem};
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapEncoder, BitmapPixelFormat};
use windows::Storage::{CreationCollisionOption, FileAccessMode, StorageFolder};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D11::{
    ID3D11DeviceContext, ID3D11Resource, ID3D11Texture2D, D3D11_CPU_ACCESS_READ,
    D3D11_MAPPED_SUBRESOURCE, D3D11_MAP_READ, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
};
use windows::Win32::System::WinRT::RoUninitialize;
use windows::Win32::System::WinRT::{
    Graphics::Capture::IGraphicsCaptureItemInterop, RoInitialize, RO_INIT_MULTITHREADED,
};

use super::capture;
use super::d3d;
use anyhow::Context as _;
use std::{borrow::Cow, sync::mpsc::sync_channel};

fn create_capture_item_for_window(window_handle: HWND) -> Result<GraphicsCaptureItem> {
    let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
    unsafe { interop.CreateForWindow(window_handle) }
}

/// # Safety
/// mapped は Map で読み込み可能になった BGRA テクスチャを指し、戻り値の使用中は
/// Unmap しないこと。各行の先頭 width * 4 バイトだけを読み、パディングには触れない。
pub(super) unsafe fn pack_pixels(
    mapped: &D3D11_MAPPED_SUBRESOURCE,
    width: usize,
    height: usize,
) -> anyhow::Result<Cow<'_, [u8]>> {
    let row = width.checked_mul(4).context("invalid texture width")?;
    let pitch = mapped.RowPitch as usize;
    anyhow::ensure!(
        !mapped.pData.is_null()
            && row > 0
            && row <= pitch
            && height > 0
            && height <= isize::MAX as usize / pitch,
        "invalid mapped texture"
    );
    let src = mapped.pData.cast::<u8>();
    if row == pitch {
        return Ok(Cow::Borrowed(std::slice::from_raw_parts(src, row * height)));
    }

    let mut packed = Vec::with_capacity(row * height);
    for y in 0..height {
        packed.extend_from_slice(std::slice::from_raw_parts(src.add(y * pitch), row));
    }
    Ok(Cow::Owned(packed))
}

fn capture_to_file(hwnd: HWND, filepath: &str) -> anyhow::Result<()> {
    let item = create_capture_item_for_window(hwnd)?;

    let item_size = item.Size()?;

    let d3d_device = d3d::create_d3d_device()?;
    let d3d_context = unsafe { d3d_device.GetImmediateContext()? };
    let device = d3d::create_direct3d_device(&d3d_device)?;
    let frame_pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
        &device,
        DirectXPixelFormat::B8G8R8A8UIntNormalized,
        1,
        item_size,
    )?;
    let session = frame_pool.CreateCaptureSession(&item)?;

    let (sender, receiver) = sync_channel(1);
    frame_pool.FrameArrived(
        &TypedEventHandler::<Direct3D11CaptureFramePool, IInspectable>::new({
            move |frame_pool, _| {
                if let Some(pool) = frame_pool.as_ref() {
                    // 最初のフレームだけを使う。終了処理中のコールバックも待たせない。
                    let _ = sender.try_send(pool.TryGetNextFrame());
                }
                Ok(())
            }
        }),
    )?;
    session.StartCapture()?;

    let texture = unsafe {
        let frame = receiver.recv()??;

        let source_texture: ID3D11Texture2D =
            d3d::get_d3d_interface_from_object(&frame.Surface()?)?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        source_texture.GetDesc(&mut desc);
        desc.BindFlags = 0;
        desc.MiscFlags = 0;
        desc.Usage = D3D11_USAGE_STAGING;
        desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        let copy_texture = {
            let mut texture = None;
            d3d_device.CreateTexture2D(&desc, None, Some(&mut texture))?;
            texture.context("cannot create texture")?
        };

        d3d_context.CopyResource(Some(&copy_texture.cast()?), Some(&source_texture.cast()?));

        session.Close()?;
        frame_pool.Close()?;

        copy_texture
    };

    save_texture(&d3d_context, &texture, filepath)
}

pub(super) fn save_texture(
    context: &ID3D11DeviceContext,
    texture: &ID3D11Texture2D,
    filepath: &str,
) -> anyhow::Result<()> {
    let filepath = std::path::Path::new(filepath);
    let folder_path = filepath.parent().context("cannot get folder path")?;
    let file_name = filepath.file_name().context("cannot get file name")?;
    let folder = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(folder_path))?.get()?;
    let file = folder
        .CreateFileAsync(
            &HSTRING::from(file_name),
            CreationCollisionOption::ReplaceExisting,
        )?
        .get()?;

    let stream = file.OpenAsync(FileAccessMode::ReadWrite)?.get()?;
    let encoder = BitmapEncoder::CreateAsync(BitmapEncoder::PngEncoderId()?, &stream)?.get()?;
    let resource: ID3D11Resource = texture.cast()?;
    let mut desc = D3D11_TEXTURE2D_DESC::default();
    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();

    unsafe {
        texture.GetDesc(&mut desc);
        context.Map(Some(&resource), 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
        // SetPixelData が返るまでマップを保持する。PNG 圧縮とディスク書き込みの前に解放する。
        let result =
            pack_pixels(&mapped, desc.Width as usize, desc.Height as usize).and_then(|pixels| {
                encoder.SetPixelData(
                    BitmapPixelFormat::Bgra8,
                    BitmapAlphaMode::Premultiplied,
                    desc.Width,
                    desc.Height,
                    1.0,
                    1.0,
                    &pixels,
                )?;
                Ok(())
            });
        context.Unmap(Some(&resource), 0);
        result?;
    }
    encoder.FlushAsync()?.get()?;
    Ok(())
}

pub(super) fn with_winrt(operation: impl FnOnce() -> anyhow::Result<()>) -> anyhow::Result<()> {
    unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
    let result = operation();
    unsafe { RoUninitialize() };
    result
}

pub fn take_screenshot_by_process_id(process_id: u32, filepath: &str) -> anyhow::Result<()> {
    with_winrt(|| capture_to_file(capture::find_capture_hwnd(process_id)?, filepath))
}

pub fn take_screenshot_by_top_window(filepath: &str) -> anyhow::Result<()> {
    with_winrt(|| capture_to_file(capture::find_top_window()?, filepath))
}
