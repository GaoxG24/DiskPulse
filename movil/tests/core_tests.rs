use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};

use diskpulse::core::archives::{ArchiveFormat, ArchiveOutcome, compress_paths, extract_archive};
use diskpulse::core::rutas::{Rutas, valid_filename};
use diskpulse::core::scanner::{
    classify_wa, decode_hndgp_name, find_duplicates, scan_clean_and_duplicates, scan_recoverable,
    scan_whatsapp,
};
use diskpulse::core::shredder::shred_file;
use diskpulse::core::trash::TrashStore;
use diskpulse::models::WaType;

fn make_temp_dir(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("dp_test_{}_{name}", std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

#[test]
fn test_rutas_protection_blocks_android_data_and_obb() {
    let root = make_temp_dir("rutas");
    let protected_data = root.join("Android/data/pkg/file.txt");
    let protected_obb = root.join("Android/obb/pkg/main.obb");
    let allowed = root.join("Download/doc.pdf");
    fs::create_dir_all(protected_data.parent().unwrap()).unwrap();
    fs::create_dir_all(protected_obb.parent().unwrap()).unwrap();
    fs::create_dir_all(allowed.parent().unwrap()).unwrap();
    fs::write(&protected_data, b"x").unwrap();
    fs::write(&protected_obb, b"x").unwrap();
    fs::write(&allowed, b"x").unwrap();

    let rutas = Rutas::new(root.clone(), Vec::new());
    assert!(rutas.can_edit(&protected_data).is_none());
    assert!(rutas.can_edit(&protected_obb).is_none());
    assert!(rutas.can_edit(&allowed).is_some());
    assert!(!valid_filename("foo/bar"));
    assert!(valid_filename("foto.jpg"));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn test_trash_store_roundtrip_and_permanent_delete() {
    let root = make_temp_dir("trash");
    let app_dir = root.join(".app_files");
    let docs = root.join("Documents");
    fs::create_dir_all(&docs).unwrap();
    let sample = docs.join("nota.txt");
    fs::write(&sample, b"hola diskpulse").unwrap();

    let rutas = Rutas::new(root.clone(), Vec::new());
    let trash = TrashStore::new(app_dir);

    let item = trash.send_to_trash(&sample, &rutas).unwrap();
    assert!(!sample.exists());
    assert_eq!(trash.list_items(&rutas).len(), 1);

    let restored = trash.restore(&item, &rutas).unwrap();
    assert!(restored.exists());
    assert!(trash.list_items(&rutas).is_empty());

    let item2 = trash.send_to_trash(&restored, &rutas).unwrap();
    trash.delete_forever(&item2, &rutas).unwrap();
    assert!(trash.list_items(&rutas).is_empty());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn test_archive_zip_aes_and_targz_roundtrip() {
    let root = make_temp_dir("arch");
    let src = root.join("hola.txt");
    fs::write(&src, b"contenido secreto").unwrap();

    let ArchiveOutcome::Ok(zip_path) = compress_paths(
        &[src.clone()],
        &root,
        "secreto",
        ArchiveFormat::Zip,
        Some("clave123"),
    ) else {
        panic!("zip compress failed");
    };

    assert_eq!(
        extract_archive(&zip_path, None),
        ArchiveOutcome::NeedPassword
    );
    assert!(matches!(
        extract_archive(&zip_path, Some("mala")),
        ArchiveOutcome::WrongPassword
    ));
    let ArchiveOutcome::Ok(out_dir) = extract_archive(&zip_path, Some("clave123")) else {
        panic!("zip decrypt failed");
    };
    assert_eq!(
        fs::read_to_string(out_dir.join("hola.txt")).unwrap(),
        "contenido secreto"
    );

    let ArchiveOutcome::Ok(tgz_path) =
        compress_paths(&[src], &root, "respaldo", ArchiveFormat::TarGz, None)
    else {
        panic!("targz compress failed");
    };
    let ArchiveOutcome::Ok(tgz_out) = extract_archive(&tgz_path, None) else {
        panic!("targz extract failed");
    };
    assert_eq!(
        fs::read_to_string(tgz_out.join("hola.txt")).unwrap(),
        "contenido secreto"
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn test_cleaner_duplicates_shredder_whatsapp_and_recovery() {
    let root = make_temp_dir("scan");
    let dl = root.join("Download");
    let empty_dir = root.join("Vacia");
    let wa_imgs = root.join("Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Images");
    let wa_sent = wa_imgs.join("Sent");
    fs::create_dir_all(&dl).unwrap();
    fs::create_dir_all(&empty_dir).unwrap();
    fs::create_dir_all(&wa_sent).unwrap();

    let d1 = root.join("a.bin");
    let d2 = dl.join("b.bin");
    fs::write(&d1, vec![42u8; 4096]).unwrap();
    fs::write(&d2, vec![42u8; 4096]).unwrap();
    fs::write(dl.join("tmp.part"), b"123").unwrap();
    fs::write(wa_imgs.join("rec.jpg"), b"img1").unwrap();
    fs::write(wa_sent.join("env.jpg"), b"img2").unwrap();

    let rutas = Rutas::new(root.clone(), Vec::new());
    let cancel = AtomicBool::new(false);
    let out = scan_clean_and_duplicates(&rutas, &dl, &cancel, |_, _| {});
    assert!(!out.duplicates.is_empty());
    let dup_groups = find_duplicates(&out.all_files, 1, &cancel);
    assert_eq!(dup_groups.len(), 1);
    assert_eq!(dup_groups[0].files.len(), 2);

    let wa = scan_whatsapp(&rutas);
    assert!(wa.iter().any(|g| g.kind == WaType::Photos));
    assert!(wa.iter().any(|g| g.kind == WaType::Sent));
    assert_eq!(classify_wa(&["WhatsApp Voice Notes".into()]), Some(WaType::VoiceNotes));

    // Honor .hndgp base32 + recovery scan
    let trashed_dir = root.join("Pictures/.Trash");
    fs::create_dir_all(&trashed_dir).unwrap();
    fs::write(trashed_dir.join(".trashed-1700000000-foto.jpg"), [0xFF, 0xD8, 0xFF, 0xE0]).unwrap();
    let rec = scan_recoverable(&rutas, None);
    assert_eq!(rec.len(), 1);
    assert_eq!(rec[0].name, "foto.jpg");
    assert!(decode_hndgp_name("invalido.hndgp").is_none());

    // Shredder overwrite
    let counter = AtomicU64::new(0);
    shred_file(&d1, &cancel, &counter).unwrap();
    assert!(!d1.exists());
    assert!(counter.load(std::sync::atomic::Ordering::Relaxed) >= 8192);

    let _ = fs::remove_dir_all(&root);
}
