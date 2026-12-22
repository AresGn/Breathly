//! Suppression définitive d'un élément ancré (ADR 0018, ticket #82), dans un dossier temporaire.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use breathly_platform::fake::link_directory;
use breathly_platform::{
    ActionError, ByteSize, CanonicalPath, ItemDeleter, PathAnchor, SystemItemDeleter,
};
use tempfile::TempDir;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

struct Bench(TempDir);

impl Bench {
    fn new() -> TestResult<Self> {
        let bench = Self(tempfile::tempdir()?);
        fs::create_dir_all(bench.path("cache/inner/deep"))?;
        fs::write(bench.path("cache/inner/a.bin"), "a")?;
        fs::write(bench.path("cache/inner/deep/b.bin"), "b")?;
        fs::create_dir(bench.path("protected"))?;
        fs::write(bench.path("protected/a.bin"), "à garder")?;
        Ok(bench)
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.0.path().join(relative)
    }

    fn anchor(&self, item: &Path) -> TestResult<PathAnchor> {
        let root = CanonicalPath::resolve(&self.path("cache"))?;
        Ok(PathAnchor::open(&root, &CanonicalPath::resolve(item)?)?)
    }

    fn assert_protected(&self) -> TestResult {
        assert_eq!(
            fs::read_to_string(self.path("protected/a.bin"))?,
            "à garder"
        );
        Ok(())
    }
}

#[test]
fn a_file_is_removed_and_its_neighbours_stay() -> TestResult {
    let bench = Bench::new()?;
    let item = bench.path("cache/inner/a.bin");
    SystemItemDeleter.delete(&bench.anchor(&item)?)?;
    assert!(!item.exists());
    assert!(bench.path("cache/inner/deep/b.bin").exists());
    Ok(())
}

#[test]
fn a_folder_is_removed_with_its_content() -> TestResult {
    let bench = Bench::new()?;
    SystemItemDeleter.delete(&bench.anchor(&bench.path("cache/inner"))?)?;
    assert!(!bench.path("cache/inner").exists());
    assert!(bench.path("cache").exists());
    Ok(())
}

#[test]
fn a_link_inside_a_folder_is_removed_and_never_followed() -> TestResult {
    let bench = Bench::new()?;
    link_directory(
        &bench.path("cache/inner/deep/lien"),
        &bench.path("protected"),
    )?;
    SystemItemDeleter.delete(&bench.anchor(&bench.path("cache/inner"))?)?;
    assert!(!bench.path("cache/inner").exists());
    bench.assert_protected()
}

/// `deep/b.bin` disparaît, puis `inner` refuse de perdre `deep`. L'administrateur passe outre les permissions : la
/// CI ne tourne pas sous ce compte.
#[cfg(unix)]
#[test]
fn a_deletion_cut_by_an_error_says_what_is_lost() -> TestResult {
    use std::os::unix::fs::PermissionsExt;

    let bench = Bench::new()?;
    let (inner, deep) = (bench.path("cache/inner"), bench.path("cache/inner/deep"));
    fs::remove_file(inner.join("a.bin"))?;
    let anchor = bench.anchor(&inner)?;
    fs::set_permissions(&inner, fs::Permissions::from_mode(0o500))?;
    let is_enforced = fs::write(inner.join("probe"), "").is_err();
    let first = SystemItemDeleter.delete(&anchor);
    let second = SystemItemDeleter.delete(&anchor);
    if !is_enforced {
        return Ok(first?);
    }
    fs::set_permissions(&inner, fs::Permissions::from_mode(0o700))?;
    let freed = ByteSize::from_bytes(1);
    assert_eq!(first, Err(ActionError::Partial { freed }));
    assert_eq!(second, Err(ActionError::Failed), "plus rien n'est perdu");
    assert!(deep.exists() && !deep.join("b.bin").exists());
    Ok(())
}

/// `inner/a.bin` disparaît, puis un autre programme tient `inner/z.bin` sans partage de suppression.
#[cfg(windows)]
#[test]
fn a_deletion_cut_by_an_open_file_says_what_is_lost() -> TestResult {
    use std::os::windows::fs::OpenOptionsExt;

    let bench = Bench::new()?;
    let inner = bench.path("cache/inner");
    let held = inner.join("z.bin");
    fs::write(&held, "tenu")?;
    let anchor = bench.anchor(&inner)?;
    let program = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&held)?;
    let freed = ByteSize::from_bytes(2);
    let outcome = SystemItemDeleter.delete(&anchor);
    drop(program);
    assert_eq!(outcome, Err(ActionError::Partial { freed }));
    assert!(held.exists() && !inner.join("a.bin").exists());
    Ok(())
}

/// Remplace `cache/inner` par un lien vers le dossier protégé, où se trouve un fichier du même nom. Sous Windows,
/// l'ancre verrouille le dossier : l'échange échoue, et c'est le but.
fn swap_for_link(bench: &Bench) -> std::io::Result<()> {
    fs::rename(bench.path("cache/inner"), bench.path("parked"))?;
    link_directory(&bench.path("cache/inner"), &bench.path("protected"))
}

#[test]
fn a_parent_swapped_after_the_check_loses_no_protected_file() -> TestResult {
    let bench = Bench::new()?;
    let anchor = bench.anchor(&bench.path("cache/inner/a.bin"))?;
    let was_swapped = swap_for_link(&bench).is_ok();
    assert_eq!(was_swapped, cfg!(unix));
    SystemItemDeleter.delete(&anchor)?;
    bench.assert_protected()
}

/// Le témoin : la même attaque contre une suppression par chemin perd le fichier protégé.
#[test]
fn a_deletion_by_path_loses_the_protected_file() -> TestResult {
    let bench = Bench::new()?;
    let checked = bench.path("cache/inner/a.bin");
    assert!(checked.exists());
    swap_for_link(&bench)?;
    fs::remove_file(checked)?;
    assert!(!bench.path("protected/a.bin").exists());
    Ok(())
}

/// Un fil échange en boucle le dossier parent et un lien vers le dossier protégé. Quel que soit le moment, l'élément
/// est supprimé, refusé ou en erreur, et le fichier protégé reste.
#[test]
fn a_running_swap_loses_no_protected_file() -> TestResult {
    const WANTED: u32 = 20;
    let bench = Bench::new()?;
    let stop = AtomicBool::new(false);
    let (mut deleted, mut refused) = (0_u32, 0_u32);
    thread::scope(|scope| {
        scope.spawn(|| {
            while !stop.load(Ordering::Relaxed) {
                swap_once(&bench);
            }
        });
        let deadline = Instant::now() + Duration::from_secs(20);
        while (deleted < WANTED || refused < WANTED) && Instant::now() < deadline {
            match delete_once(&bench) {
                Ok(()) => deleted += 1,
                Err(_) => refused += 1,
            }
        }
        stop.store(true, Ordering::Relaxed);
    });
    assert!(deleted > 0 && refused > 0, "{deleted} / {refused}");
    bench.assert_protected()
}

/// Les échecs sont attendus : la suppression verrouille ou vide ces dossiers au même moment. Rien n'est écrit par
/// `cache/inner`, qui peut être le lien vers le dossier protégé.
fn swap_once(bench: &Bench) {
    let (inner, parked) = (bench.path("cache/inner"), bench.path("parked"));
    let fresh = bench.path("fresh");
    let _ = fs::create_dir(&fresh);
    let _ = fs::write(fresh.join("a.bin"), "a");
    let _ = fs::rename(&fresh, &inner);
    if fs::rename(&inner, &parked).is_ok() {
        let _ = link_directory(&inner, &bench.path("protected"));
        let _ = fs::remove_file(&inner).or_else(|_| fs::remove_dir(&inner));
        let _ = fs::remove_dir_all(&parked);
    }
}

fn delete_once(bench: &Bench) -> TestResult {
    let anchor = bench.anchor(&bench.path("cache/inner/a.bin"))?;
    Ok(SystemItemDeleter.delete(&anchor)?)
}
