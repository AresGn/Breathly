//! L'analyse inclut l'élément « corbeille » : taille lue par le fournisseur, 🟡, jamais coché (US-037.1).

use std::path::Path;

use breathly_disk::{TrashElement, trash_element};
use breathly_platform::fake::MemoryTrash;
use breathly_platform::{ByteSize, TrashProvider};
use breathly_rules::RiskLevel;

#[test]
fn the_analysis_element_reads_the_provider_size_and_stays_unselected() {
    let trash = MemoryTrash::new();
    trash.add_file("/fake/home/a.bin", ByteSize::from_bytes(100));
    trash.add_file("/fake/home/b.bin", ByteSize::from_bytes(25));
    trash.send(Path::new("/fake/home/a.bin")).unwrap();
    trash.send(Path::new("/fake/home/b.bin")).unwrap();
    let element = trash_element(&trash).unwrap();
    assert_eq!(element.id(), TrashElement::ID);
    assert_eq!(element.id(), "system-trash");
    assert_eq!(element.size(), ByteSize::from_bytes(125));
    assert_eq!(element.count(), 2);
    assert_eq!(TrashElement::risk(), RiskLevel::Review);
    assert!(!TrashElement::is_selected_by_default());
    assert_eq!(trash.list().unwrap().len(), 2);
}
