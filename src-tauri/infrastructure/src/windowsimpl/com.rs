use std::{marker::PhantomData, rc::Rc};
use windows::Win32::{
    Foundation::RPC_E_CHANGED_MODE,
    System::Com::{CoInitialize, CoUninitialize},
};

/// COM の初期化と終了は同じスレッドで行う。途中の Windows API がエラーでも必ず解放する。
pub(crate) struct ComScope {
    initialized: bool,
    _thread: PhantomData<Rc<()>>,
}

impl ComScope {
    pub(crate) fn sta() -> windows::core::Result<Self> {
        // SAFETY: 予約引数は null。成功時の解放は Drop に任せる。
        unsafe { CoInitialize(None)? };
        Ok(Self {
            initialized: true,
            _thread: PhantomData,
        })
    }

    pub(crate) fn for_reading() -> windows::core::Result<Self> {
        // シェルのオブジェクトは同じ STA で読み取る。既に別モデルのスレッドではその環境を借りる。
        match Self::sta() {
            Err(error) if error.code() == RPC_E_CHANGED_MODE => Ok(Self {
                initialized: false,
                _thread: PhantomData,
            }),
            result => result,
        }
    }
}

impl Drop for ComScope {
    fn drop(&mut self) {
        if self.initialized {
            // SAFETY: 初期化に成功したスレッドに限り、1 回だけ呼ぶ。
            unsafe { CoUninitialize() }
        }
    }
}

/// 小さな登録ではスレッドを増やさず、大量取り込みでも同時に開くシェルオブジェクト数を制限する。
pub(crate) fn batch_workers(count: usize) -> usize {
    if count <= 64 {
        return 1;
    }
    let available = std::thread::available_parallelism().map_or(1, usize::from);
    count.div_ceil(64).min(available).min(8)
}

pub(crate) fn read_wide_buffer(buffer: &[u16]) -> Result<String, std::string::FromUtf16Error> {
    let len = buffer
        .iter()
        .position(|ch| *ch == 0)
        .unwrap_or(buffer.len());
    String::from_utf16(&buffer[..len])
}
