# DiskPulse

**DiskPulse** es una utilidad gratuita y de código abierto (licencia **MIT**) escrita en **Rust** puro, inspirada en el flujo clásico de *Glary Utilities* para administración de discos y archivos, pero con diseño visual moderno (modo oscuro y claro), consumo mínimo de memoria RAM (~20–45 MB) y soporte multiplataforma (**Windows**, **Linux**, **macOS** y **Android**).

## Características principales

- **Resumen (1-Clic)**: Vista general de unidades de disco con barras de estado y accesos rápidos de escaneo.
- **Analizador de Disco**:
  - Árbol interactivo de carpetas con tamaños, porcentajes y cantidad de archivos.
  - Tabla ordenable con barras proporcionales, **Top 500 archivos más pesados** y **desglose por tipo de archivo** (Videos, Imágenes, ROMs/ISOs, Juegos/VMs, Documentos, etc.).
  - Acciones directas: abrir ubicación, copiar ruta, enviar a papelera o eliminar permanentemente con confirmación.
  - Opción para **no cruzar otros montajes/unidades en red o nube** (`rclone`, Google Drive, etc.).
- **Limpiador de Temporales y Basura**:
  - Detecta archivos temporales, miniaturas, cachés web de navegadores (sin tocar contraseñas ni historial), cachés de compilación/paquetes (`yay`, `pip`, `npm`, `cargo`), shaders GPU, registros (`.log`/`.dmp`) y papelera.
  - Clasificación clara por nivel de seguridad (`SEGURO`, `RECACHÉ`, `REVISAR`).
- **Buscador de Archivos Duplicados**:
  - Pipeline de 3 fases ultrarrápido y de baja memoria: **Tamaño exacto -> Hash parcial -> BLAKE3 completo**.
  - Selección inteligente (*Conservar más antiguo* / *Conservar más reciente*).
- **Buscador de Carpetas Vacías**: Limpieza segura en orden inverso de carpetas vacías.

## Diseño enfocado en bajo consumo

- **Sin navegador embebido (cero Electron/WebView)**: interfaz inmediata GPU/OpenGL con `egui` / `eframe`.
- **Árbol compacto en arena (`Vec<FolderNode>`)**: solo mantiene directorios en memoria y lee los archivos de la carpeta activa bajo demanda.
- **Listas virtualizadas (`show_rows`)**: renderiza únicamente las filas visibles en pantalla.

## Compilar en local (Linux)

```bash
cargo build --release
./target/release/diskpulse
```

Para instalarlo en tu menú de aplicaciones de Linux:

```bash
bash packaging/linux/install.sh
```

## Generar instaladores para Windows (.exe), Android (.apk) y macOS

El repositorio incluye [`.github/workflows/release.yml`](.github/workflows/release.yml). Al subir el proyecto a GitHub y crear un tag (por ejemplo `v0.1.0`) o ejecutar manualmente el workflow desde la pestaña **Actions**, GitHub compila automáticamente:

- **Windows**: `DiskPulse-Setup-x86_64.exe` (instalador clásico *Siguiente → Siguiente → Instalar* generado con NSIS) + versión portable `.zip`.
- **Linux**: `DiskPulse-linux-x86_64.tar.gz`.
- **Android**: `DiskPulse-android.apk` (mediante `cargo-apk` y Android NDK).
- **macOS**: `DiskPulse-macos.tar.gz`.

## Licencia

Distribuido bajo licencia **MIT**. Consulta [`LICENSE`](LICENSE).
