# DiskPulse

**DiskPulse** ayuda a ver en qué se va el espacio, limpiar lo que sobra y ordenar tus archivos. Es gratuito y de código abierto (licencia **MIT**) y tiene tres versiones principales:

| Plataforma | Hecha con | Carpeta | Versión |
|---|---|---|---|
| [Android](#android) | Rust (`eframe`/`egui`) + puente JNI | [`movil/`](../../tree/main/movil) | 2.0.0 |
| [Windows](#windows) | Rust (`eframe`/`egui`) | [`windows/`](../../tree/main/windows) | 2.0.0 |
| [Linux](#linux) | Rust (`eframe`/`egui`) | [`linux/`](../../tree/main/linux) | 2.0.0 |

Los instaladores se descargan desde [Releases](../../releases).

## Android

App para teléfonos con Android 8.0 o superior con interfaz **100 % en Rust (`eframe`/`egui`)** (conservando la paleta luminosa, el anillo multicolor animado, los cajones redondeados y las tipografías `Sora` y `Plus Jakarta Sans`) y un puente JNI mínimo para permisos e integraciones del sistema Android. Al abrirla, muestra cuánto espacio está usado y libre, y cuánto ocupa cada tipo de archivo. Para explorar y limpiar pide el acceso a los archivos, y para ver el tamaño y el uso de las apps, el acceso de uso.

- **Archivos:** explorar, buscar, copiar, mover, renombrar y crear carpetas, tanto en el teléfono como en tarjetas SD o memorias USB.
- **Comprimir y extraer:** crea ZIP (con contraseña AES-256 opcional) y TAR.GZ; extrae ZIP y TAR.GZ de forma segura.
- **Limpiar:** analiza el almacenamiento y propone qué borrar (miniaturas y temporales, carpetas vacías, instaladores APK sobrantes, entre otros). La caché de las apps se borra con la confirmación de Android.
- **Archivos grandes y duplicados:** los duplicados se confirman por tamaño, huella parcial y huella SHA-256 completa.
- **Fotos parecidas:** agrupa ráfagas y copias casi iguales mediante hash perceptual `dHash` para que elijas cuál conservar.
- **WhatsApp:** revisa las fotos, videos, audios y estados recibidos.
- **Apps:** cuánto ocupa cada una y cuáles no usas.
- **Papelera y recuperación:** lo que eliminas va a la papelera y se puede restaurar. El **borrado seguro** sobrescribe el archivo y es irreversible.
- **Aviso de poco espacio:** una notificación opcional cuando queda menos del porcentaje que elijas.
- **Transferencia local (LAN):** envío y recepción directa por TCP en red local.

## Windows

Programa de escritorio con cuatro pestañas:

- **Explorador:** acceso rápido y unidades a la izquierda, barra de direcciones y buscador. Permite crear carpetas, copiar, cortar, pegar, renombrar (`F2`), abrir y ver propiedades. `Supr` envía a la Papelera de reciclaje y `Shift+Supr` elimina para siempre. Calcula el tamaño de cada carpeta, y muestra los archivos más grandes y el reparto por tipo.
- **Limpiador de basura:** temporales del usuario y de Windows, caché de Chrome, Brave, Edge y Firefox, cachés de desarrollo (`pip`, `npm`, `cargo`, `gradle`), shaders de NVIDIA, AMD y DirectX, registros y volcados de error. No incluye la Papelera de reciclaje.
- **Duplicados:** compara tamaño, huella parcial y huella BLAKE3 completa, y deja conservar el más antiguo o el más reciente.
- **Carpetas vacías:** las encuentra y las borra.
- **Memoria:** la barra inferior muestra cuánta RAM usa el programa.

**Instalación:** ejecuta `DiskPulse-Setup-x86_64.exe` (crea accesos directos y desinstalador), o usa la versión portátil `DiskPulse-windows-x86_64-portable.zip` sin instalar.

## Linux

Comparte las cuatro pestañas de la versión de Windows (**Explorador**, **Limpiador de basura**, **Duplicados** y **Carpetas vacías**) y cambia en lo propio del sistema:

- **Limpiador:** temporales propios en `/tmp` y miniaturas; caché de Chrome, Chromium, Brave, Firefox, Edge, Vivaldi y Opera; cachés de paquetes y desarrollo (`yay`, `paru`, `pip`, `npm`, `pnpm`, `yarn`, `cargo`, `gradle`, Go); shaders de NVIDIA y Mesa; registros; y la papelera del usuario.
- **Unidades:** oculta los montajes internos del sistema para mostrar solo los útiles.

**Instalación:**

```bash
tar -xzf DiskPulse-linux-x86_64.tar.gz
cd diskpulse-linux-x86_64
bash install.sh
```

Se instala para tu usuario, en `~/.local/bin`, y aparece en el menú de aplicaciones.

## Limpieza con cuidado

En Windows y Linux cada categoría lleva una etiqueta: **SEGURO**, **RECACHÉ** (se vuelve a generar solo) o **REVISAR** (míralo antes). La caché de navegadores no toca contraseñas, sesiones ni historial.

## Estructura del repositorio

| Carpeta | Contenido |
|---|---|
| `movil/` | App Android en Rust (`eframe`/`egui`) + puente JNI. |
| `windows/` | App en Rust para Windows y su instalador. |
| `linux/` | App en Rust para Linux y su instalador. |

Cada plataforma publica sus versiones con su propia etiqueta (`movil-v*`, `windows-v*`, `linux-v*`) o de forma unificada con `v*`.

Ramas: `movil`, `windows` y `linux` contienen solo su carpeta, además de este `README` y la `LICENSE`. Se trabaja en la rama de cada plataforma y luego se une a `main`.

## Licencia

Distribuido bajo licencia **MIT**. Las librerías y fuentes de terceros de la app Android conservan sus propias licencias. Todo está en [`LICENSE`](LICENSE).
