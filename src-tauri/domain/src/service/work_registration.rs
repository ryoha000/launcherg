use crate::{
    erogamescape::NewErogamescapeInformation,
    work_parent_pack::ParentPackKey,
    works::Work,
    StrId,
};

/// Work の一意キーを表す enum
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum UniqueWorkKey {
    ErogamescapeId(i32),
    Dmm {
        store_id: String,
        category: String,
        subcategory: String,
    },
    Dlsite {
        store_id: String,
        category: String,
    },
}

/// 手動登録時のパス種別
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegisterWorkPath {
    Exe { exe_path: String },
    Lnk { lnk_path: String },
}

/// 画像適用の戦略
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImageStrategy {
    /// 常に適用
    Always,
    /// 新規 Work の場合のみ適用
    OnlyIfNew,
    /// 対象ファイルが存在しない場合のみ適用
    OnlyIfMissing,
    /// 適用しない
    Never,
}

/// 画像のソース
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImageSource {
    /// URL から取得
    FromUrl(String),
    /// EGS キャッシュから取得
    FromEgs,
    /// パス（EXE/LNK）から抽出
    FromPath(RegisterWorkPath),
}

/// 画像適用の設定
#[derive(Clone, Debug)]
pub struct ImageApply {
    pub strategy: ImageStrategy,
    pub source: ImageSource,
}

/// Work 登録時に挿入する内容
#[derive(Clone, Debug)]
pub struct WorkInsert {
    pub title: String,
    pub path: Option<RegisterWorkPath>,
    pub egs_info: Option<NewErogamescapeInformation>,
    pub icon: Option<ImageApply>,
    pub thumbnail: Option<ImageApply>,
    pub parent_pack_dmm_key: Option<ParentPackKey>,
}

/// Work 登録リクエスト
#[derive(Clone, Debug)]
pub struct WorkRegistrationRequest {
    pub keys: Vec<UniqueWorkKey>,
    pub insert: WorkInsert,
}

/// Work 登録結果
#[derive(Clone, Debug)]
pub struct WorkRegistrationResult {
    pub resolved_keys: Vec<UniqueWorkKey>,
    pub work_id: StrId<Work>,
    pub is_new_work: bool,
}

/// ローカル取り込みは保存先を識別子にし、カタログは任意の補助情報として扱う。
#[derive(Clone, Debug)]
pub struct LocalWorkRegistrationRequest {
    pub source_path: String,
    pub egs_id: Option<i32>,
    pub insert: WorkInsert,
}

/// Work 登録サービス（単一API・バッチ対応）
#[trait_variant::make(Send)]
#[mockall::automock]
pub trait WorkRegistrationService {
    async fn update_catalog(
        &self,
        work_id: StrId<Work>,
        egs_id: i32,
        title: String,
        thumbnail_url: String,
    ) -> anyhow::Result<()>;
    async fn register_local(
        &self,
        requests: Vec<LocalWorkRegistrationRequest>,
    ) -> anyhow::Result<Vec<WorkRegistrationResult>>;
    /// Work を登録（バッチ対応、N+1回避）
    async fn register(
        &self,
        requests: Vec<WorkRegistrationRequest>,
    ) -> anyhow::Result<Vec<WorkRegistrationResult>>;
}
