//! Quarantaine de Linux (ADR 0018, tickets #71 et #81), dans des dossiers temporaires avec une fausse corbeille qui
//! déplace vraiment les fichiers.
#![cfg(target_os = "linux")]

use std::error::Error;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use breathly_platform::fake::FolderTrash;
use breathly_platform::{
    ActionError, CanonicalPath, ItemTrasher, PathAnchor, PlatformError, SystemItemTrasher,
    TrashItem, TrashItemId, TrashProvider,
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

    fn state(&self) -> PathBuf {
        self.path("state/breathly")
    }

    fn quarantine(&self) -> PathBuf {
        self.state().join("quarantine")
    }

    fn file(&self, relative: &str, content: &str) -> TestResult<PathBuf> {
        let path = self.path(relative);
        fs::write(&path, content)?;
        Ok(path)
    }

    fn anchor(&self, item: &Path) -> TestResult<PathAnchor> {
        let root = CanonicalPath::resolve(&self.path("cache"))?;
        Ok(PathAnchor::open(&root, &CanonicalPath::resolve(item)?)?)
    }

    fn trash(&self, item: &Path) -> TestResult<Result<TrashItemId, ActionError>> {
        let anchor = self.anchor(item)?;
        Ok(SystemItemTrasher::new(self.trash.clone(), &self.state()).trash(&anchor))
    }
}

fn entries(folder: &Path) -> TestResult<usize> {
    Ok(fs::read_dir(folder)?.count())
}

#[test]
fn a_file_reaches_the_trash_under_its_own_name() -> TestResult {
    let bench = Bench::new()?;
    let item = bench.file("cache/inner/rapport.odt", "texte")?;
    let id = bench.trash(&item)??;
    assert!(!item.exists());
    assert_eq!(fs::read_to_string(bench.trash.content(&id))?, "texte");
    let listed = bench.trash.list()?;
    assert_eq!(listed[0].original_path.file_name(), item.file_name());
    assert!(listed[0].original_path.starts_with(bench.quarantine()));
    assert_eq!(entries(&bench.quarantine())?, 0);
    Ok(())
}

#[test]
fn a_folder_reaches_the_trash_with_its_content_and_its_links() -> TestResult {
    let bench = Bench::new()?;
    let precious = bench.file("precious.txt", "à garder")?;
    bench.file("cache/inner/a.bin", "a")?;
    symlink(&precious, bench.path("cache/inner/lien"))?;
    let id = bench.trash(&bench.path("cache/inner"))??;
    assert!(!bench.path("cache/inner").exists());
    let content = bench.trash.content(&id);
    assert_eq!(fs::read_to_string(content.join("a.bin"))?, "a");
    assert!(
        content
            .join("lien")
            .symlink_metadata()?
            .file_type()
            .is_symlink()
    );
    assert_eq!(fs::read_to_string(precious)?, "à garder");
    Ok(())
}

#[test]
fn the_quarantine_belongs_to_its_owner_only() -> TestResult {
    let bench = Bench::new()?;
    let first = bench.file("cache/a.bin", "a")?;
    bench.trash(&first)??;
    let mode =
        |path: &Path| -> TestResult<u32> { Ok(fs::metadata(path)?.permissions().mode() & 0o777) };
    assert_eq!(mode(&bench.quarantine())?, 0o700);
    fs::set_permissions(bench.quarantine(), fs::Permissions::from_mode(0o755))?;
    let second = bench.file("cache/b.bin", "b")?;
    bench.trash(&second)??;
    assert_eq!(mode(&bench.quarantine())?, 0o700);
    Ok(())
}

#[test]
fn a_link_in_place_of_the_quarantine_is_refused() -> TestResult {
    let bench = Bench::new()?;
    fs::create_dir_all(bench.state())?;
    fs::create_dir(bench.path("elsewhere"))?;
    symlink(bench.path("elsewhere"), bench.quarantine())?;
    let item = bench.file("cache/a.bin", "a")?;
    assert_eq!(bench.trash(&item)?, Err(ActionError::Failed));
    assert!(item.exists());
    assert_eq!(entries(&bench.path("elsewhere"))?, 0);
    Ok(())
}

#[test]
fn an_item_on_another_volume_stays_in_place() -> TestResult {
    let bench = Bench::new()?;
    let other = tempfile::tempdir_in("/dev/shm")?;
    let volume = |path: &Path| -> TestResult<u64> { Ok(fs::metadata(path)?.dev()) };
    assert_ne!(
        volume(other.path())?,
        volume(bench.sandbox.path())?,
        "l'essai demande deux volumes"
    );
    let item = bench.file("cache/a.bin", "a")?;
    let trasher = SystemItemTrasher::new(bench.trash.clone(), other.path());
    assert_eq!(
        trasher.trash(&bench.anchor(&item)?),
        Err(ActionError::CrossVolume)
    );
    assert_eq!(fs::read_to_string(item)?, "a");
    assert!(bench.trash.list()?.is_empty());
    assert_eq!(entries(&other.path().join("quarantine"))?, 0);
    Ok(())
}

/// Un logiciel recrée le fichier d'origine pendant l'envoi, puis la corbeille refuse.
struct Reoccupied(PathBuf);

impl TrashProvider for Reoccupied {
    fn send(&self, _path: &Path) -> Result<TrashItemId, PlatformError> {
        fs::write(&self.0, "nouveau").map_err(|_| PlatformError::TrashSourceMissing)?;
        Err(PlatformError::TrashUnavailable)
    }

    fn list(&self) -> Result<Vec<TrashItem>, PlatformError> {
        Err(PlatformError::TrashUnavailable)
    }

    fn restore(&self, _items: &[TrashItemId]) -> Result<(), PlatformError> {
        Err(PlatformError::TrashUnavailable)
    }

    fn purge(&self, _items: &[TrashItemId]) -> Result<(), PlatformError> {
        Err(PlatformError::TrashUnavailable)
    }
}

#[test]
fn coming_back_never_overwrites_a_new_file() -> TestResult {
    let bench = Bench::new()?;
    let item = bench.file("cache/a.bin", "ancien")?;
    let trasher = SystemItemTrasher::new(Arc::new(Reoccupied(item.clone())), &bench.state());
    assert_eq!(
        trasher.trash(&bench.anchor(&item)?),
        Err(ActionError::LeftInQuarantine)
    );
    assert_eq!(fs::read_to_string(&item)?, "nouveau");
    let slot = fs::read_dir(bench.quarantine())?
        .next()
        .ok_or("quarantaine vide")??;
    assert_eq!(fs::read_to_string(slot.path().join("a.bin"))?, "ancien");
    Ok(())
}

#[test]
fn a_folder_swapped_for_a_link_after_the_check_loses_no_protected_file() -> TestResult {
    let bench = Bench::new()?;
    let item = bench.file("cache/inner/a.bin", "cache")?;
    fs::create_dir(bench.path("protected"))?;
    let protected = bench.file("protected/a.bin", "à garder")?;
    let anchor = bench.anchor(&item)?;
    fs::rename(bench.path("cache/inner"), bench.path("moved"))?;
    symlink(bench.path("protected"), bench.path("cache/inner"))?;
    let id = SystemItemTrasher::new(bench.trash.clone(), &bench.state()).trash(&anchor)?;
    assert_eq!(fs::read_to_string(protected)?, "à garder");
    assert_eq!(fs::read_to_string(bench.trash.content(&id))?, "cache");
    Ok(())
}
