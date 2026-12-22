//! Module `platform` : abstraction du système d'exploitation (processus, mémoire, disques, températures, corbeille, chemins standard). Seul crate qui peut contenir du code propre à un OS et, sous conditions, du `unsafe` (ADR 0011).
//!
//! Les ports (design 0002 §5) sont des traits synchrones (ADR 0013). Leurs faux, en mémoire, sont dans le module
//! `fake`, compilé avec la fonctionnalité `fake` que les autres crates activent en dépendance de développement.
//! Les adapters réels arrivent avec les tickets de chaque vague.

mod clock;
mod disk;
mod error;
mod item_action;
mod open_file;
mod paths;
mod private_fs;
mod process;
mod random;
mod safe_path;
mod system;
#[cfg(any(windows, target_os = "linux"))]
mod system_item_deleter;
#[cfg(any(windows, target_os = "linux"))]
mod system_item_trasher;
mod system_paths;
#[cfg(any(windows, target_os = "linux"))]
mod system_trash;
mod temp_guard;
mod temperature;
mod trash;
mod units;

#[cfg(any(test, feature = "fake"))]
pub mod fake;

pub use clock::{Clock, SystemClock};
pub use disk::{DiskInspector, Volume, VolumeRole, VolumeSpace};
pub use error::{Measure, PlatformError};
pub use item_action::{ActionError, ItemDeleter, ItemTrasher};
pub use open_file::{OpenFileInspector, OpenFileStatus, SystemOpenFiles};
pub use paths::{StandardPath, StandardPaths, UserFolder};
pub use private_fs::{append_private, write_private};
pub use process::{
    Executable, ExecutableOrigin, MemoryUsage, Packaging, ProcessInspector, ProcessRole,
    ProcessSnapshot,
};
pub use random::fill_random;
pub use safe_path::{AnchorRefusal, CanonicalPath, MeasureError, PathAnchor};
pub use system::{CpuTimes, MemoryStatus, SwapDevice, SwapKind, SwapStatus, SystemInspector};
#[cfg(any(windows, target_os = "linux"))]
pub use system_item_deleter::SystemItemDeleter;
#[cfg(any(windows, target_os = "linux"))]
pub use system_item_trasher::SystemItemTrasher;
pub use system_paths::SystemStandardPaths;
#[cfg(any(windows, target_os = "linux"))]
pub use system_trash::SystemTrash;
pub use temperature::{TemperatureReader, TemperatureReading};
pub use trash::{TrashItem, TrashItemId, TrashProvider};
pub use units::{ByteSize, Celsius, InvalidValue, ProcessId, ProcessName};
