use std::sync::Arc;

use crate::{
    repositorymock::{TestRepositories, TestRepositoryManager},
    work_thumbnail::WorkThumbnailUseCase,
};
use domain::service::save_path_resolver::SavePathResolver;

struct TestResolver(String);
impl SavePathResolver for TestResolver {
    fn root_dir(&self) -> String {
        self.0.clone()
    }
}

#[tokio::test]
async fn enqueue_missing_catalog_thumbnails_画像のない登録作品のみ再取得する() {
    let dir = tempfile::tempdir().unwrap();
    let resolver = Arc::new(TestResolver(dir.path().to_string_lossy().into_owned()));
    let existing = resolver.thumbnail_png_path("existing");
    std::fs::write(existing, b"existing image").unwrap();
    let repos = TestRepositories::default();
    {
        let mut work = repos.work.lock().await;
        work.expect_list_catalog_thumbnail_sources().returning(|| {
            Box::pin(async {
                Ok(vec![
                    ("missing".into(), " https://example.com/cover.jpg ".into()),
                    ("existing".into(), "https://example.com/cover.jpg".into()),
                    (
                        "invalid".into(),
                        "https://www.suruga-ya.jp/database/pics/game/0.jpg".into(),
                    ),
                    ("empty".into(), "".into()),
                ])
            })
        });
    }
    {
        let mut queue = repos.image_queue.lock().await;
        queue
            .expect_ensure_catalog_thumbnails()
            .times(1)
            .withf(|images| {
                images.len() == 1
                    && images[0].0 == "https://example.com/cover.jpg"
                    && images[0].1.ends_with("missing.webp")
            })
            .returning(|_| Box::pin(async { Ok(()) }));
    }
    let usecase = WorkThumbnailUseCase::new(Arc::new(TestRepositoryManager::new(repos)), resolver);
    assert_eq!(
        usecase.enqueue_missing_catalog_thumbnails().await.unwrap(),
        1
    );
}

#[test]
fn thumbnail_dimensions_新旧の表紙を読み途中で切れたwebpは補完しない() {
    use crate::work_thumbnail::thumbnail_dimensions;

    // Arrange
    let dir = tempfile::tempdir().unwrap();
    let (width, height) = (127, 91);
    let image = image::RgbaImage::from_fn(width, height, |x, y| {
        image::Rgba([x as u8, y as u8, (x * y) as u8, (x + y) as u8])
    });
    let rgb = image::DynamicImage::ImageRgba8(image.clone()).into_rgb8();
    let opaque = webp::Encoder::from_rgb(rgb.as_raw(), width, height)
        .encode_simple(false, 85.0)
        .unwrap()
        .to_vec();
    let transparent = webp::Encoder::from_rgba(image.as_raw(), width, height)
        .encode_simple(false, 85.0)
        .unwrap()
        .to_vec();
    let lossless = webp::Encoder::from_rgba(image.as_raw(), width, height)
        .encode_lossless()
        .to_vec();
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(image)
        .write_to(&mut png, image::ImageOutputFormat::Png)
        .unwrap();
    let mut bad_chunk = opaque.clone();
    bad_chunk[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
    let mut bad_container = opaque.clone();
    bad_container[4..8].copy_from_slice(&10u32.to_le_bytes());
    let dimensions = Some((width, height));
    struct Case<'a> {
        name: &'a str,
        bytes: &'a [u8],
        expected: Option<(u32, u32)>,
    }
    for case in [
        Case {
            name: "通常.webp",
            bytes: &opaque,
            expected: dimensions,
        },
        Case {
            name: "透明.WEBP",
            bytes: &transparent,
            expected: dimensions,
        },
        Case {
            name: "可逆.webp",
            bytes: &lossless,
            expected: dimensions,
        },
        Case {
            name: "旧形式.png",
            bytes: png.get_ref(),
            expected: dimensions,
        },
        Case {
            name: "不完全.webp",
            bytes: &opaque[..opaque.len() - 1],
            expected: None,
        },
        Case {
            name: "途中.webp",
            bytes: &lossless[..64],
            expected: None,
        },
        Case {
            name: "空.webp",
            bytes: &[],
            expected: None,
        },
        Case {
            name: "ファイル名だけ.webp",
            bytes: png.get_ref(),
            expected: None,
        },
        Case {
            name: "長すぎるチャンク.webp",
            bytes: &bad_chunk,
            expected: None,
        },
        Case {
            name: "短すぎる宣言.webp",
            bytes: &bad_container,
            expected: None,
        },
    ] {
        let path = dir.path().join(case.name);
        std::fs::write(&path, case.bytes).unwrap();
        // Act
        let actual = thumbnail_dimensions(&path);
        // Assert
        assert_eq!(actual, case.expected, "{}", case.name);
    }
    assert_eq!(thumbnail_dimensions(&dir.path().join("消失.webp")), None);
}
