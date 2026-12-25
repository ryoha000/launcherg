use std::{fs, io::Cursor, sync::Arc};

use crate::{
    save_path_resolver::{DbSavePathResolver, StoragePathSettings, StoragePathSettingsStore},
    sqliterepository::{sqliterepository::SqliteRepositoryManager, tests::TestDatabase},
    thumbnail::ThumbnailServiceImpl,
};
use domain::{
    repository::{
        save_image_queue::ImageSaveQueueRepository, works::WorkRepository, RepositoriesExt,
    },
    save_image_queue::{ImagePreprocess, ImageSrcType},
    service::save_path_resolver::SavePathResolver,
    works::NewWork,
};
use usecase::work_thumbnail::WorkThumbnailUseCase;
use wiremock::{matchers::path, Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn get_original_image_旧形式からの移行と再表示と取得失敗() {
    let server = MockServer::start().await;
    let db = TestDatabase::new().await.unwrap();
    let repo = db.sqlite_repository();
    let dir = tempfile::tempdir().unwrap();
    let settings = Arc::new(StoragePathSettingsStore::new(StoragePathSettings::default()));
    let resolver = Arc::new(DbSavePathResolver::new(
        dir.path().to_string_lossy().into_owned(),
        settings.clone(),
    ));
    let service = ThumbnailServiceImpl::new(resolver.clone());
    let manager = Arc::new(SqliteRepositoryManager::new(Arc::new(db.pool.clone())));
    let usecase = WorkThumbnailUseCase::new(manager, resolver.clone());

    for (name, format) in [
        ("jpeg", Some(image::ImageFormat::Jpeg)),
        ("png", Some(image::ImageFormat::Png)),
        ("invalid", None),
    ] {
        settings.set(StoragePathSettings::default());
        let id = repo
            .work()
            .upsert(&NewWork { title: name.into() })
            .await
            .unwrap();
        let png = resolver.thumbnail_png_path(&id.value);
        image::RgbImage::new(400, 300).save(&png).unwrap();
        assert_eq!(resolver.thumbnail_path(&id.value), png);
        let mut bytes = Cursor::new(Vec::new());
        if let Some(format) = format {
            image::RgbImage::new(560, 420)
                .write_to(&mut bytes, format)
                .unwrap();
        }
        let bytes = bytes.into_inner();
        let route = format!("/{name}.jpg");
        Mock::given(path(&route))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(bytes.clone()))
            .expect(1)
            .mount(&server)
            .await;
        let mut queue = repo.image_queue();
        let job = queue
            .enqueue(
                &format!("{}{route}", server.uri()),
                ImageSrcType::Url,
                &png,
                ImagePreprocess::ResizeForWidth400,
            )
            .await
            .unwrap();
        queue.mark_finished(job).await.unwrap();

        let first = usecase.get_original_image(id.value.clone(), &service).await;
        if format.is_none() {
            assert!(first.is_err());
            assert_eq!(resolver.thumbnail_path(&id.value), png);
            assert_eq!(image::image_dimensions(&png).unwrap(), (400, 300));
            continue;
        }
        let original = first.unwrap().unwrap();
        settings.set(StoragePathSettings {
            image_storage_dir: Some(dir.path().join("custom").to_string_lossy().into_owned()),
            ..Default::default()
        });
        let second = usecase
            .get_original_image(id.value.clone(), &service)
            .await
            .unwrap();
        assert_eq!(second.as_ref(), Some(&original));
        assert_eq!(fs::read(&original).unwrap(), bytes);
        assert_eq!(image::image_dimensions(original).unwrap(), (560, 420));
        let webp = resolver.thumbnail_path(&id.value);
        assert!(webp.ends_with(".webp"));
        assert_eq!(image::image_dimensions(&webp).unwrap(), (400, 300));
        assert_eq!(
            image::guess_format(&fs::read(webp).unwrap()).unwrap(),
            image::ImageFormat::WebP
        );
        let size = repo
            .work()
            .find_details_by_work_id(id)
            .await
            .unwrap()
            .unwrap()
            .thumbnail_size
            .unwrap();
        assert_eq!((size.width, size.height), (400, 300));
    }
}

#[tokio::test]
async fn drain_until_empty_旧キューとカタログ変更でも最新の元画像とwebpを使う() {
    use crate::{image_queue_worker::ImageQueueWorker, windowsimpl::windows::Windows};
    use domain::thumbnail::ThumbnailService;

    let db = TestDatabase::new().await.unwrap();
    let repo = db.sqlite_repository();
    let dir = tempfile::tempdir().unwrap();
    let resolver = Arc::new(DbSavePathResolver::new(
        dir.path().to_string_lossy().into_owned(),
        Arc::new(StoragePathSettingsStore::new(StoragePathSettings::default())),
    ));
    let service = ThumbnailServiceImpl::new(resolver.clone());
    let manager = Arc::new(SqliteRepositoryManager::new(Arc::new(db.pool.clone())));
    let worker = ImageQueueWorker::new(manager, resolver.clone(), Arc::new(Windows::new()));
    let id = repo
        .work()
        .upsert(&NewWork {
            title: "queue".into(),
        })
        .await
        .unwrap();
    let webp = resolver.thumbnail_webp_path(&id.value);
    for (ext, dst, height) in [
        ("jpg", resolver.thumbnail_png_path(&id.value), 300),
        ("png", webp.clone(), 250),
    ] {
        let src = dir.path().join(format!("input.{ext}"));
        image::RgbImage::new(800, height * 2).save(&src).unwrap();
        repo.image_queue()
            .enqueue(
                &src.to_string_lossy(),
                ImageSrcType::Path,
                &dst,
                ImagePreprocess::ResizeForWidth400,
            )
            .await
            .unwrap();

        worker.drain_until_empty().await.unwrap();

        let original = service.cached_original(&id).unwrap();
        assert_eq!(fs::read(original).unwrap(), fs::read(src).unwrap());
        assert_eq!(resolver.thumbnail_path(&id.value), webp);
        assert_eq!(image::image_dimensions(&webp).unwrap(), (400, height));
    }
}
