use std::num::NonZeroU32;

use anyhow::Context;
use fast_image_resize as fr;

/// アイコンと表紙の両方で、デコード済みの RGBA とアルファ乗算の結果を共有する。
pub(crate) struct ResizeSource {
    image: fr::Image<'static>,
    has_alpha: bool,
}

impl ResizeSource {
    pub fn new(img: image::DynamicImage) -> anyhow::Result<Self> {
        let has_alpha = img.color().has_alpha();
        let mut image = fr::Image::from_vec_u8(
            NonZeroU32::new(img.width()).context("invalid width")?,
            NonZeroU32::new(img.height()).context("invalid height")?,
            img.into_rgba8().into_raw(),
            fr::PixelType::U8x4,
        )?;
        if has_alpha {
            fr::MulDiv::default().multiply_alpha_inplace(&mut image.view_mut())?;
        }
        Ok(Self { image, has_alpha })
    }

    pub fn dimensions(&self) -> (u32, u32) {
        (self.image.width().get(), self.image.height().get())
    }

    pub fn resize(
        &self,
        width: u32,
        height: u32,
        filter: fr::FilterType,
    ) -> anyhow::Result<Vec<u8>> {
        let mut dst = fr::Image::new(
            NonZeroU32::new(width).context("invalid dst width")?,
            NonZeroU32::new(height).context("invalid dst height")?,
            self.image.pixel_type(),
        );
        let mut view = dst.view_mut();
        let mut resizer = fr::Resizer::new(fr::ResizeAlg::Convolution(filter));
        resizer.resize(&self.image.view(), &mut view)?;
        if self.has_alpha {
            fr::MulDiv::default().divide_alpha_inplace(&mut view)?;
        }
        Ok(dst.into_vec())
    }
}
