use std::sync::Arc;

use crate::{
    repositorymock::{TestRepositories, TestRepositoryManager},
    work_thumbnail::WorkThumbnailUseCase,
};
use domain::{
    all_game_cache::AllGameCacheOneWithThumbnailUrl,
    service::save_path_resolver::SavePathResolver,
    works::{Work, WorkDetails},
    Id, StrId,
};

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
        work.expect_list_all_details().returning(|| {
            Box::pin(async {
                let make = |id: &str, egs: i32| {
                    WorkDetails::new(
                        Work::new(StrId::new(id.into()), id.into()),
                        None,
                        None,
                        Some(egs),
                        None,
                        None,
                    )
                };
                Ok(vec![
                    make("missing", 1),
                    make("existing", 1),
                    make("invalid", 2),
                    make("empty", 3),
                ])
            })
        });
    }
    {
        let mut cache = repos.all_game_cache.lock().await;
        cache.expect_get_by_ids().returning(|_| {
            Box::pin(async {
                Ok(vec![
                    AllGameCacheOneWithThumbnailUrl {
                        id: 1,
                        gamename: "valid".into(),
                        thumbnail_url: "https://example.com/cover.jpg".into(),
                    },
                    AllGameCacheOneWithThumbnailUrl {
                        id: 2,
                        gamename: "invalid".into(),
                        thumbnail_url: "https://www.suruga-ya.jp/database/pics/game/0.jpg".into(),
                    },
                    AllGameCacheOneWithThumbnailUrl {
                        id: 3,
                        gamename: "empty".into(),
                        thumbnail_url: "".into(),
                    },
                ])
            })
        });
    }
    {
        let mut queue = repos.image_queue.lock().await;
        queue
            .expect_enqueue()
            .times(1)
            .withf(|src, _, dst, _| {
                src == "https://example.com/cover.jpg" && dst.ends_with("missing.webp")
            })
            .returning(|_, _, _, _| Box::pin(async { Ok(Id::new(1)) }));
    }
    let usecase = WorkThumbnailUseCase::new(Arc::new(TestRepositoryManager::new(repos)), resolver);
    assert_eq!(
        usecase.enqueue_missing_catalog_thumbnails().await.unwrap(),
        1
    );
}
