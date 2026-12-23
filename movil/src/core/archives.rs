use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{AesMode, CompressionMethod, ZipArchive, ZipWriter};

use crate::core::rutas::unique_dest;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveFormat {
    Zip,
    TarGz,
}

impl ArchiveFormat {
    pub fn ext(self) -> &'static str {
        match self {
            Self::Zip => "zip",
            Self::TarGz => "tar.gz",
        }
    }

    pub fn supports_password(self) -> bool {
        matches!(self, Self::Zip)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveOutcome {
    Ok(PathBuf),
    NeedPassword,
    WrongPassword,
    Unsupported,
    Failed(String),
}

pub fn is_archive_name(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    [".zip", ".tar.gz", ".tgz", ".tar", ".gz"]
        .iter()
        .any(|ext| low.ends_with(ext) && low.len() > ext.len())
}

pub fn strip_archive_ext(name: &str) -> String {
    let low = name.to_ascii_lowercase();
    for ext in [".tar.gz", ".tgz", ".zip", ".tar", ".gz"] {
        if low.ends_with(ext) && name.len() > ext.len() {
            return name[..name.len() - ext.len()].to_string();
        }
    }
    name.to_string()
}

pub fn compress_paths(
    sources: &[PathBuf],
    dest_dir: &Path,
    base_name: &str,
    format: ArchiveFormat,
    password: Option<&str>,
) -> ArchiveOutcome {
    if sources.is_empty() {
        return ArchiveOutcome::Failed("Sin archivos".to_string());
    }
    let clean_name = base_name.trim().trim_end_matches('.');
    if clean_name.is_empty() {
        return ArchiveOutcome::Failed("Nombre inválido".to_string());
    }
    let full_name = format!("{clean_name}.{}", format.ext());
    let dest = unique_dest(dest_dir, &full_name);

    let res = match format {
        ArchiveFormat::Zip => write_zip(sources, &dest, password),
        ArchiveFormat::TarGz => write_tar_gz(sources, &dest),
    };
    match res {
        Ok(()) => ArchiveOutcome::Ok(dest),
        Err(e) => {
            let _ = fs::remove_file(&dest);
            ArchiveOutcome::Failed(e)
        }
    }
}

fn write_zip(sources: &[PathBuf], dest: &Path, password: Option<&str>) -> Result<(), String> {
    let file = File::create(dest).map_err(|e| e.to_string())?;
    let mut zw = ZipWriter::new(file);
    let pw = password.filter(|s| !s.is_empty());

    for src in sources {
        let root_name = src
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "item".to_string());
        if src.is_dir() {
            let mut stack: Vec<PathBuf> = vec![src.clone()];
            while let Some(cur) = stack.pop() {
                let rel = cur.strip_prefix(src).unwrap_or(&cur);
                let rel_str = rel.to_string_lossy().replace('\\', "/");
                let zip_name = if rel_str.is_empty() {
                    root_name.clone()
                } else {
                    format!("{root_name}/{rel_str}")
                };
                let Ok(meta) = fs::symlink_metadata(&cur) else {
                    continue;
                };
                if meta.file_type().is_symlink() {
                    continue;
                }
                if meta.is_dir() {
                    let opts = SimpleFileOptions::default();
                    zw.add_directory(format!("{zip_name}/"), opts)
                        .map_err(|e| e.to_string())?;
                    if let Ok(rd) = fs::read_dir(&cur) {
                        for entry in rd.flatten() {
                            stack.push(entry.path());
                        }
                    }
                } else if meta.is_file() {
                    let mut opts = SimpleFileOptions::default()
                        .compression_method(CompressionMethod::Deflated);
                    if let Some(pass) = pw {
                        opts = opts.with_aes_encryption(AesMode::Aes256, pass);
                    }
                    zw.start_file(zip_name, opts).map_err(|e| e.to_string())?;
                    let mut f = File::open(&cur).map_err(|e| e.to_string())?;
                    io::copy(&mut f, &mut zw).map_err(|e| e.to_string())?;
                }
            }
        } else if src.is_file() {
            let mut opts =
                SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            if let Some(pass) = pw {
                opts = opts.with_aes_encryption(AesMode::Aes256, pass);
            }
            zw.start_file(root_name, opts).map_err(|e| e.to_string())?;
            let mut f = File::open(src).map_err(|e| e.to_string())?;
            io::copy(&mut f, &mut zw).map_err(|e| e.to_string())?;
        }
    }

    zw.finish().map_err(|e| e.to_string())?;
    Ok(())
}

fn write_tar_gz(sources: &[PathBuf], dest: &Path) -> Result<(), String> {
    let file = File::create(dest).map_err(|e| e.to_string())?;
    let gz = GzEncoder::new(file, Compression::default());
    let mut tb = tar::Builder::new(gz);
    for src in sources {
        let name = src
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "item".to_string());
        if src.is_dir() {
            tb.append_dir_all(&name, src).map_err(|e| e.to_string())?;
        } else if src.is_file() {
            tb.append_path_with_name(src, &name)
                .map_err(|e| e.to_string())?;
        }
    }
    let gz = tb.into_inner().map_err(|e| e.to_string())?;
    gz.finish().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn extract_archive(archive_path: &Path, password: Option<&str>) -> ArchiveOutcome {
    let Some(parent) = archive_path.parent() else {
        return ArchiveOutcome::Failed("Ruta inválida".to_string());
    };
    let name = archive_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "archivo".to_string());
    let low = name.to_ascii_lowercase();

    if low.ends_with(".zip") {
        let base = strip_archive_ext(&name);
        let dest_dir = unique_dest(parent, &base);
        if let Err(e) = fs::create_dir_all(&dest_dir) {
            return ArchiveOutcome::Failed(e.to_string());
        }
        return match extract_zip(archive_path, &dest_dir, password) {
            ArchiveOutcome::Ok(_) => ArchiveOutcome::Ok(dest_dir),
            other => {
                let _ = fs::remove_dir_all(&dest_dir);
                other
            }
        };
    }

    if low.ends_with(".tar.gz") || low.ends_with(".tgz") {
        let base = strip_archive_ext(&name);
        let dest_dir = unique_dest(parent, &base);
        if let Err(e) = fs::create_dir_all(&dest_dir) {
            return ArchiveOutcome::Failed(e.to_string());
        }
        let res = File::open(archive_path)
            .map_err(|e| e.to_string())
            .and_then(|f| {
                let gz = GzDecoder::new(f);
                let mut ar = tar::Archive::new(gz);
                unpack_tar_safe(&mut ar, &dest_dir)
            });
        return match res {
            Ok(()) => ArchiveOutcome::Ok(dest_dir),
            Err(e) => {
                let _ = fs::remove_dir_all(&dest_dir);
                ArchiveOutcome::Failed(e)
            }
        };
    }

    if low.ends_with(".tar") {
        let base = strip_archive_ext(&name);
        let dest_dir = unique_dest(parent, &base);
        if let Err(e) = fs::create_dir_all(&dest_dir) {
            return ArchiveOutcome::Failed(e.to_string());
        }
        let res = File::open(archive_path)
            .map_err(|e| e.to_string())
            .and_then(|f| {
                let mut ar = tar::Archive::new(f);
                unpack_tar_safe(&mut ar, &dest_dir)
            });
        return match res {
            Ok(()) => ArchiveOutcome::Ok(dest_dir),
            Err(e) => {
                let _ = fs::remove_dir_all(&dest_dir);
                ArchiveOutcome::Failed(e)
            }
        };
    }

    if low.ends_with(".gz") {
        let base = strip_archive_ext(&name);
        let dest_file = unique_dest(parent, &base);
        let res = (|| -> Result<(), String> {
            let f = File::open(archive_path).map_err(|e| e.to_string())?;
            let mut gz = GzDecoder::new(f);
            let mut out = File::create(&dest_file).map_err(|e| e.to_string())?;
            io::copy(&mut gz, &mut out).map_err(|e| e.to_string())?;
            Ok(())
        })();
        return match res {
            Ok(()) => ArchiveOutcome::Ok(dest_file),
            Err(e) => {
                let _ = fs::remove_file(&dest_file);
                ArchiveOutcome::Failed(e)
            }
        };
    }

    ArchiveOutcome::Unsupported
}

fn safe_rel_path(raw: &str) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for comp in Path::new(&raw.replace('\\', "/")).components() {
        match comp {
            Component::Normal(p) => {
                let s = p.to_string_lossy();
                let sanitized: String = s
                    .chars()
                    .map(|c| {
                        if "\"*:<>?|".contains(c) || (c as u32) < 32 {
                            '_'
                        } else {
                            c
                        }
                    })
                    .collect();
                if !sanitized.is_empty() {
                    out.push(sanitized);
                }
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    if out.as_os_str().is_empty() {
        None
    } else {
        Some(out)
    }
}

fn extract_zip(path: &Path, dest_dir: &Path, password: Option<&str>) -> ArchiveOutcome {
    let Ok(file) = File::open(path) else {
        return ArchiveOutcome::Failed("No se pudo abrir el archivo ZIP".to_string());
    };
    let mut archive = match ZipArchive::new(file) {
        Ok(a) => a,
        Err(e) => return ArchiveOutcome::Failed(e.to_string()),
    };

    for i in 0..archive.len() {
        let entry_res = match password.filter(|p| !p.is_empty()) {
            Some(pw) => archive.by_index_decrypt(i, pw.as_bytes()),
            None => archive.by_index(i),
        };
        let mut entry = match entry_res {
            Ok(f) => f,
            Err(ZipError::InvalidPassword) => {
                return if password.is_none() {
                    ArchiveOutcome::NeedPassword
                } else {
                    ArchiveOutcome::WrongPassword
                };
            }
            Err(ZipError::UnsupportedArchive(msg)) if msg.to_ascii_lowercase().contains("password") => {
                return ArchiveOutcome::NeedPassword;
            }
            Err(e) => return ArchiveOutcome::Failed(e.to_string()),
        };

        let Some(rel) = safe_rel_path(entry.name()) else {
            continue;
        };
        let out_path = dest_dir.join(rel);
        if entry.is_dir() {
            let _ = fs::create_dir_all(&out_path);
        } else {
            if let Some(parent) = out_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let Ok(mut out) = File::create(&out_path) else {
                return ArchiveOutcome::Failed("Error creando archivo extraído".to_string());
            };
            if let Err(e) = io::copy(&mut entry, &mut out) {
                let msg = e.to_string().to_ascii_lowercase();
                if msg.contains("password") || msg.contains("invalid") {
                    return if password.is_none() {
                        ArchiveOutcome::NeedPassword
                    } else {
                        ArchiveOutcome::WrongPassword
                    };
                }
                return ArchiveOutcome::Failed(e.to_string());
            }
        }
    }
    ArchiveOutcome::Ok(dest_dir.to_path_buf())
}

fn unpack_tar_safe<R: io::Read>(ar: &mut tar::Archive<R>, dest_dir: &Path) -> Result<(), String> {
    let entries = ar.entries().map_err(|e| e.to_string())?;
    for entry in entries {
        let mut entry = entry.map_err(|e| e.to_string())?;
        let raw_path = entry
            .path()
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .to_string();
        let Some(rel) = safe_rel_path(&raw_path) else {
            continue;
        };
        let out = dest_dir.join(rel);
        if entry.header().entry_type().is_dir() {
            fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        } else if entry.header().entry_type().is_file() {
            if let Some(p) = out.parent() {
                fs::create_dir_all(p).map_err(|e| e.to_string())?;
            }
            let mut f = File::create(&out).map_err(|e| e.to_string())?;
            io::copy(&mut entry, &mut f).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
