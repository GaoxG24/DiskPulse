use std::fs::{self, File};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::core::rutas::unique_dest;

/// Envía archivos por TCP directo en la misma red Wi-Fi (`ip:puerto`).
pub fn send_files_lan(
    target_addr: &str,
    files: &[PathBuf],
    mut progress_cb: impl FnMut(usize, usize, &str),
) -> Result<usize, String> {
    let mut stream = TcpStream::connect(target_addr.trim()).map_err(|e| e.to_string())?;
    let count = files.len() as u32;
    stream.write_all(b"DPTR1").map_err(|e| e.to_string())?;
    stream
        .write_all(&count.to_be_bytes())
        .map_err(|e| e.to_string())?;

    let mut sent = 0usize;
    let mut buf = vec![0u8; 65_536];
    for (idx, path) in files.iter().enumerate() {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "archivo".to_string());
        let name_bytes = name.as_bytes();
        let meta = fs::metadata(path).map_err(|e| e.to_string())?;
        let size = meta.len();

        stream
            .write_all(&(name_bytes.len() as u16).to_be_bytes())
            .map_err(|e| e.to_string())?;
        stream.write_all(name_bytes).map_err(|e| e.to_string())?;
        stream
            .write_all(&size.to_be_bytes())
            .map_err(|e| e.to_string())?;

        let mut f = File::open(path).map_err(|e| e.to_string())?;
        loop {
            let n = f.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            stream.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        }
        sent += 1;
        progress_cb(idx + 1, files.len(), &name);
    }
    let _ = stream.flush();
    Ok(sent)
}

/// Abre un receptor TCP en `0.0.0.0:port` y guarda archivos recibidos en `save_dir` (por ejemplo `Descargas/DiskPulse`).
pub fn receive_files_lan(
    port: u16,
    save_dir: &Path,
    cancel: Arc<AtomicBool>,
    mut progress_cb: impl FnMut(&str),
) -> Result<usize, String> {
    fs::create_dir_all(save_dir).map_err(|e| e.to_string())?;
    let listener = TcpListener::bind(("0.0.0.0", port)).map_err(|e| e.to_string())?;
    listener
        .set_nonblocking(true)
        .map_err(|e| e.to_string())?;

    let stream = loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelado".to_string());
        }
        match listener.accept() {
            Ok((s, _)) => break s,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
            Err(e) => return Err(e.to_string()),
        }
    };
    let _ = stream.set_nonblocking(false);
    let mut reader = stream;

    let mut magic = [0u8; 5];
    reader.read_exact(&mut magic).map_err(|e| e.to_string())?;
    if &magic != b"DPTR1" {
        return Err("Código/protocolo inválido".to_string());
    }

    let mut count_b = [0u8; 4];
    reader.read_exact(&mut count_b).map_err(|e| e.to_string())?;
    let count = u32::from_be_bytes(count_b) as usize;

    let mut received = 0usize;
    let mut buf = vec![0u8; 65_536];
    for _ in 0..count {
        let mut nlen_b = [0u8; 2];
        reader.read_exact(&mut nlen_b).map_err(|e| e.to_string())?;
        let nlen = u16::from_be_bytes(nlen_b) as usize;
        let mut name_b = vec![0u8; nlen.min(512)];
        reader.read_exact(&mut name_b).map_err(|e| e.to_string())?;
        let raw_name = String::from_utf8_lossy(&name_b).to_string();
        let safe_name = Path::new(&raw_name)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "archivo".to_string());

        let mut sz_b = [0u8; 8];
        reader.read_exact(&mut sz_b).map_err(|e| e.to_string())?;
        let mut rem = u64::from_be_bytes(sz_b);

        let dest = unique_dest(save_dir, &safe_name);
        let mut out = File::create(&dest).map_err(|e| e.to_string())?;
        while rem > 0 {
            let chunk = (rem as usize).min(buf.len());
            reader
                .read_exact(&mut buf[..chunk])
                .map_err(|e| e.to_string())?;
            out.write_all(&buf[..chunk]).map_err(|e| e.to_string())?;
            rem -= chunk as u64;
        }
        received += 1;
        progress_cb(&safe_name);
    }
    Ok(received)
}
