use super::{capture, take};
use std::{borrow::Cow, time::Instant};
use windows::Win32::{Foundation::HWND, Graphics::Direct3D11::D3D11_MAPPED_SUBRESOURCE};

#[test]
fn select_window_起動元を優先し子はウィンドウの列挙順で選ぶ() {
    struct Case {
        name: &'static str,
        windows: &'static [(u32, HWND)],
        expected: Option<HWND>,
        lookup: bool,
    }
    for case in [
        Case {
            name: "起動元なら親子関係を取得しない",
            windows: &[(3, HWND(1)), (1, HWND(2))],
            expected: Some(HWND(2)),
            lookup: false,
        },
        Case {
            name: "小さな起動元を除外し手前の子を選ぶ",
            windows: &[(1, HWND(0)), (3, HWND(3)), (2, HWND(2))],
            expected: Some(HWND(3)),
            lookup: true,
        },
        Case {
            name: "終了したランチャーの子も対象",
            windows: &[(4, HWND(1)), (2, HWND(2))],
            expected: Some(HWND(2)),
            lookup: true,
        },
        Case {
            name: "無関係なウィンドウは選ばない",
            windows: &[(4, HWND(4)), (1, HWND(0))],
            expected: None,
            lookup: true,
        },
    ] {
        let mut looked_up = false;
        let selected = capture::select_window(
            case.windows,
            1,
            |hwnd| hwnd.0 != 0,
            |parent| {
                assert_eq!(parent, 1);
                looked_up = true;
                Ok([2, 3].into_iter().collect())
            },
        );
        assert_eq!(selected.ok(), case.expected, "{}", case.name);
        assert_eq!(case.lookup, looked_up, "{}", case.name);
    }
}

fn mapped_bytes(
    input: &[u8],
    width: usize,
    height: usize,
    pitch: usize,
) -> anyhow::Result<Cow<'_, [u8]>> {
    assert!(height * pitch <= input.len());
    let mapped = D3D11_MAPPED_SUBRESOURCE {
        pData: input.as_ptr().cast_mut().cast(),
        RowPitch: pitch.try_into().unwrap(),
        ..Default::default()
    };
    // テスト中は入力を読み取り専用で保持し、借用時には同じ入力のスライスを返す。
    match unsafe { take::pack_pixels(&mapped, width, height) }? {
        Cow::Borrowed(pixels) => {
            assert_eq!(pixels.as_ptr(), input.as_ptr());
            Ok(Cow::Borrowed(&input[..pixels.len()]))
        }
        Cow::Owned(pixels) => Ok(Cow::Owned(pixels)),
    }
}

#[test]
fn pack_pixels_連続なら借用し余白付きなら有効画素だけを複製する() {
    struct Case {
        pitch: usize,
        input: &'static [u8],
        expected: Option<bool>,
    }
    for case in [
        Case {
            pitch: 4,
            input: &[1, 2, 3, 4, 5, 6, 7, 8],
            expected: Some(true),
        },
        Case {
            pitch: 6,
            input: &[1, 2, 3, 4, 9, 9, 5, 6, 7, 8, 9, 9],
            expected: Some(false),
        },
        Case {
            pitch: 3,
            input: &[1, 2, 3, 4, 5, 6],
            expected: None,
        },
        Case {
            pitch: 0,
            input: &[],
            expected: None,
        },
    ] {
        let actual = mapped_bytes(case.input, 1, 2, case.pitch);
        let borrowed = actual
            .as_ref()
            .ok()
            .map(|pixels| matches!(pixels, Cow::Borrowed(_)));
        assert_eq!(borrowed, case.expected, "pitch={}", case.pitch);
        if let Ok(pixels) = actual {
            assert_eq!(&*pixels, &[1, 2, 3, 4, 5, 6, 7, 8]);
        }
    }
}

#[test]
#[ignore = "task bench:tauri:capture で明示的に実行する"]
fn bench_capture_画面を撮らずに探索と4k画像の準備を測る() {
    // HWND の探索だけを行う。画面データにはアクセスしない。
    for _ in 0..7 {
        let start = Instant::now();
        let result = capture::find_capture_hwnd(u32::MAX);
        let elapsed = start.elapsed();
        assert_eq!(result.unwrap_err().to_string(), "No capture window found");
        println!("window_lookup={elapsed:?}");
    }
    for (width, pitch) in [(3840, 15360), (3837, 15360)] {
        let source = vec![127; pitch * 2160];
        for _ in 0..7 {
            let start = Instant::now();
            let packed = mapped_bytes(std::hint::black_box(&source), width, 2160, pitch).unwrap();
            std::hint::black_box(packed.as_ref());
            let elapsed = start.elapsed();
            assert_eq!(packed.len(), width * 4 * 2160);
            println!("prepare_{width}={elapsed:?}");
        }
    }
}

#[test]
#[ignore = "task bench:tauri:capture で Windows の D3D11 と PNG エンコーダーを検証する"]
fn bench_capture_合成テクスチャの全画素をpng保存後に照合する() {
    use windows::Win32::Graphics::{
        Direct3D11::{
            D3D11_CPU_ACCESS_READ, D3D11_SUBRESOURCE_DATA, D3D11_TEXTURE2D_DESC,
            D3D11_USAGE_STAGING,
        },
        Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC},
    };

    take::with_winrt(|| {
        let device = super::d3d::create_d3d_device()?;
        let context = unsafe { device.GetImmediateContext()? };
        let temp = tempfile::tempdir()?;
        for (width, height) in [(256u32, 64u32), (259, 131)] {
            let file = temp.path().join(format!("テスト {width}.png"));
            let mut bgra = Vec::new();
            for y in 0..height {
                for x in 0..width {
                    bgra.extend_from_slice(&[x as u8, y as u8, (x + y) as u8, 255]);
                }
            }
            let desc = D3D11_TEXTURE2D_DESC {
                Width: width,
                Height: height,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_STAGING,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                ..Default::default()
            };
            let input = D3D11_SUBRESOURCE_DATA {
                pSysMem: bgra.as_ptr().cast(),
                SysMemPitch: width * 4,
                ..Default::default()
            };
            let mut texture = None;
            unsafe { device.CreateTexture2D(&desc, Some(&input), Some(&mut texture))? };
            take::save_texture(&context, &texture.unwrap(), &file.to_string_lossy())?;
            let decoded = image::open(file)?.to_rgba8();
            assert_eq!(decoded.dimensions(), (width, height));
            for (x, y, rgba) in decoded.enumerate_pixels() {
                assert_eq!(rgba.0, [(x + y) as u8, y as u8, x as u8, 255]);
            }
        }
        Ok(())
    })
    .unwrap();
}
