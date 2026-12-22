//! Envoi d'un élément ancré à la corbeille, sous Linux et sous Windows (ADR 0018, ticket #81) : dossiers temporaires et
//! fausse corbeille qui déplace vraiment les fichiers.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use breathly_platform::fake::{FolderTrash, TrashMood, link_directory};
use breathly_platform::{
    ActionError, CanonicalPath, ItemTrasher, PathAnchor, SystemItemTrasher, TrashItemId,
};
use tempfile::TempDir;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

struct Bench {
    sandbox: TempDir,
    trash: Arc<FolderTrash>,
}

impl Bench {
    fn new() -> TestResult<Self> {
        let sandbox = tempfile::tempdir()?;
        fs::create_dir_all(sandbox.path().join("cache/inner"))?;
        fs::create_dir(sandbox.path().join("trash"))?;
        let trash = Arc::new(FolderTrash::new(sandbox.path().join("trash")));
        Ok(Self { sandbox, trash })
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.sandbox.path().join(relative)
    }

    fn trash(&self, item: &Path) -> TestResult<Result<TrashItemId, ActionError>> {
        let root = CanonicalPath::resolve(&self.path("cache"))?;
        let anchor = PathAnchor::open(&root, &CanonicalPath::resolve(item)?)?;
        Ok(SystemItemTrasher::new(self.trash.clone(), &self.path("state")).trash(&anchor))
    }
}

#[test]
fn a_file_goes_to_the_trash_with_its_content() -> TestResult {
    let bench = Bench::new()?;
    let item = bench.path("cache/inner/a.bin");
    fs::write(&item, "a")?;
    let id = bench.trash(&item)??;
    assert!(!item.exists());
    assert_eq!(fs::read_to_string(bench.trash.content(&id))?, "a");
    Ok(())
}

#[test]
fn a_folder_goes_to_the_trash_without_following_its_links() -> TestResult {
    let bench = Bench::new()?;
    let protected = bench.path("protected");
    fs::create_dir(&protected)?;
    fs::write(protected.join("keep.txt"), "à garder")?;
    fs::write(bench.path("cache/inner/a.bin"), "a")?;
    link_directory(&bench.path("cache/inner/lien"), &protected)?;
    let id = bench.trash(&bench.path("cache/inner"))??;
    assert!(!bench.path("cache/inner").exists());
    assert_eq!(
        fs::read_to_string(bench.trash.content(&id).join("a.bin"))?,
        "a"
    );
    assert_eq!(fs::read_to_string(protected.join("keep.txt"))?, "à garder");
    Ok(())
}

#[test]
fn a_refused_item_is_never_deleted() -> TestResult {
    let bench = Bench::new()?;
    bench.trash.set_mood(TrashMood::Refuses);
    let item = bench.path("cache/inner/a.bin");
    fs::write(&item, "a")?;
    assert_eq!(bench.trash(&item)?, Err(ActionError::TrashRefused));
    assert_eq!(fs::read_to_string(item)?, "a");
    Ok(())
}

#[test]
fn an_unconfirmed_item_is_reported_as_such() -> TestResult {
    let bench = Bench::new()?;
    bench.trash.set_mood(TrashMood::TakesWithoutConfirming);
    let item = bench.path("cache/a.bin");
    fs::write(&item, "a")?;
    assert_eq!(bench.trash(&item)?, Err(ActionError::TrashUnconfirmed));
    assert_eq!(fs::read_dir(bench.path("trash"))?.count(), 1);
    Ok(())
}
