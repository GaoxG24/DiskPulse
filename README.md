# DiskPulse

**DiskPulse** es un administrador de archivos, analizador de espacio en disco, limpiador de basura y buscador de duplicados gratuito y de código abierto (licencia **MIT**) escrito en **Rust** puro (`eframe`/`egui`), optimizado para consumir poca memoria RAM (~25–45 MB de datos) y funcionar en **Windows**, **Linux**, **macOS** y **Android**.

## Características principales (v1.0.0)

- **Explorador de Archivos estilo Windows**:
  - Panel lateral izquierdo con **Acceso rápido** (*Este equipo*, *Inicio*, *Documentos*, *Descargas*, *Imágenes*, *Música*, *Videos*), **Dispositivos y unidades** y **Herramientas**.
  - Barra de navegación (*Atrás*, *Adelante*, *Subir*, *Actualizar*), barra de direcciones editable, breadcrumbs y buscador en tiempo real.
  - Acciones completas de archivo y carpeta: **Nueva carpeta**, **Copiar**, **Cortar**, **Pegar**, **Renombrar** (`F2`), **Abrir**, **Mover a papelera** (`Del`), **Eliminar permanentemente** (`Shift+Del`), selección múltiple con casillas, menú contextual con clic derecho y **Propiedades**.
  - Botón **Calcular tamaños** integrado para ver tamaños totales y barras de porcentaje directamente en cada carpeta, además de **Top 500 archivos pesados** y **desglose por tipo de archivo**.
- **Limpiador de Temporales y Basura**:
  - Detecta temporales del sistema/usuario, miniaturas, cachés web de navegadores (sin tocar contraseñas ni historial), cachés de desarrollo/paquetes (`yay`, `pip`, `npm`, `cargo`, `gradle`), shaders GPU, registros (`.log`/`.dmp`) y papelera.
  - Etiquetas claras de seguridad (`SEGURO`, `RECACHÉ`, `REVISAR`).
- **Buscador de Archivos Duplicados**:
  - Pipeline rápido en 3 fases: **Tamaño exacto -> Hash parcial -> BLAKE3 completo** con selección inteligente (*Conservar más antiguo* / *Conservar más reciente*).
- **Buscador de Carpetas Vacías**: Limpieza ordenada de abajo hacia arriba.

## Estructura del repositorio

| Carpeta | Contenido |
|---|---|
| `movil/` | App Android (Kotlin). Sus versiones se publican con etiquetas `movil-v*`. |
| `windows/` | App en Rust para Windows y su instalador. |
| `linux/` | App en Rust para Linux y su instalador. De aqui salen tambien las versiones de macOS y Android en Rust. |

Las versiones de escritorio se publican con etiquetas `v*`.

Ramas: `movil`, `windows` y `linux` cambian solo la carpeta de su mismo nombre.

## Instalar en Linux desde el Release

```bash
tar -xzf DiskPulse-linux-x86_64.tar.gz
cd diskpulse-linux-x86_64
bash install.sh
```

## Licencia

Distribuido bajo licencia **MIT**. Consulta [`LICENSE`](LICENSE).
