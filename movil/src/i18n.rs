use crate::models::{Category, CleanCat, CleanSafety, FileKind, LangPref, ThemePref, WaType};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Es,
    En,
}

impl Lang {
    pub fn resolve(pref: LangPref, sys_lang: &str) -> Self {
        match pref {
            LangPref::Es => Self::Es,
            LangPref::En => Self::En,
            LangPref::System => {
                if sys_lang.to_ascii_lowercase().starts_with("es") {
                    Self::Es
                } else {
                    Self::En
                }
            }
        }
    }
}

pub struct Tr {
    pub lang: Lang,
}

impl Tr {
    pub fn new(lang: Lang) -> Self {
        Self { lang }
    }

    pub fn t(&self, es: &'static str, en: &'static str) -> &'static str {
        match self.lang {
            Lang::Es => es,
            Lang::En => en,
        }
    }

    pub fn nav_home(&self) -> &'static str { self.t("Inicio", "Home") }
    pub fn nav_files(&self) -> &'static str { self.t("Archivos", "Files") }
    pub fn nav_clean(&self) -> &'static str { self.t("Limpiar", "Clean") }
    pub fn nav_transfer(&self) -> &'static str { self.t("Transferir", "Share") }
    pub fn nav_settings(&self) -> &'static str { self.t("Ajustes", "Settings") }

    pub fn splash_tagline(&self) -> &'static str { self.t("Cada cosa en su cajón", "A place for everything") }
    pub fn beta(&self) -> &'static str { "Beta" }
    pub fn back(&self) -> &'static str { self.t("Atrás", "Back") }
    pub fn cancel(&self) -> &'static str { self.t("Cancelar", "Cancel") }
    pub fn ok(&self) -> &'static str { self.t("Aceptar", "OK") }
    pub fn close(&self) -> &'static str { self.t("Cerrar", "Close") }
    pub fn create(&self) -> &'static str { self.t("Crear", "Create") }
    pub fn open(&self) -> &'static str { self.t("Abrir", "Open") }
    pub fn delete(&self) -> &'static str { self.t("Eliminar", "Delete") }
    pub fn copy(&self) -> &'static str { self.t("Copiar", "Copy") }
    pub fn move_(&self) -> &'static str { self.t("Mover", "Move") }
    pub fn paste_here(&self) -> &'static str { self.t("Pegar aquí", "Paste here") }
    pub fn rename(&self) -> &'static str { self.t("Renombrar", "Rename") }
    pub fn properties(&self) -> &'static str { self.t("Propiedades", "Properties") }
    pub fn search(&self) -> &'static str { self.t("Buscar", "Search") }
    pub fn search_here(&self) -> &'static str { self.t("Buscar en esta carpeta", "Search this folder") }
    pub fn sort(&self) -> &'static str { self.t("Ordenar", "Sort") }
    pub fn sort_name(&self) -> &'static str { self.t("Nombre", "Name") }
    pub fn sort_size(&self) -> &'static str { self.t("Tamaño", "Size") }
    pub fn sort_date(&self) -> &'static str { self.t("Fecha", "Date") }
    pub fn sort_type(&self) -> &'static str { self.t("Tipo", "Type") }
    pub fn new_folder(&self) -> &'static str { self.t("Nueva carpeta", "New folder") }
    pub fn select_all(&self) -> &'static str { self.t("Seleccionar todo", "Select all") }
    pub fn clear_sel(&self) -> &'static str { self.t("Quitar selección", "Clear") }
    pub fn all(&self) -> &'static str { self.t("Todos", "All") }
    pub fn retry(&self) -> &'static str { self.t("Reintentar", "Retry") }

    pub fn internal_storage(&self) -> &'static str { self.t("Almacenamiento interno", "Internal storage") }
    pub fn ram_memory(&self) -> &'static str { self.t("Memoria RAM", "RAM Memory") }
    pub fn ram_available(&self) -> &'static str { self.t("Disponible", "Available") }
    pub fn ram_app(&self) -> &'static str { self.t("App DiskPulse", "DiskPulse App") }
    pub fn phone_drive(&self) -> &'static str { self.t("Teléfono", "Phone") }
    pub fn used(&self) -> &'static str { self.t("Usado", "Used") }
    pub fn free(&self) -> &'static str { self.t("Libre", "Free") }
    pub fn total(&self) -> &'static str { self.t("Total", "Total") }
    pub fn others(&self) -> &'static str { self.t("Otros", "Other") }
    pub fn no_data(&self) -> &'static str { self.t("Sin datos", "No data") }
    pub fn categories(&self) -> &'static str { self.t("Categorías", "Categories") }
    pub fn clean(&self) -> &'static str { self.t("Limpiar", "Clean") }

    pub fn cat_name(&self, cat: Category) -> &'static str {
        match cat {
            Category::Images => self.t("Imágenes", "Images"),
            Category::Videos => self.t("Videos", "Videos"),
            Category::Audio => self.t("Audio", "Audio"),
            Category::Docs => self.t("Documentos", "Documents"),
            Category::Apps => self.t("Apps", "Apps"),
            Category::Downloads => self.t("Descargas", "Downloads"),
        }
    }

    pub fn kind_name(&self, k: FileKind) -> &'static str {
        match k {
            FileKind::Image => self.t("Imagen", "Image"),
            FileKind::Video => self.t("Video", "Video"),
            FileKind::Audio => self.t("Audio", "Audio"),
            FileKind::Doc => self.t("Documento", "Document"),
            FileKind::Apk => "APK",
            FileKind::Zip => self.t("Comprimido", "Archive"),
            FileKind::Folder => self.t("Carpeta", "Folder"),
            FileKind::Other => self.t("Otro", "Other"),
        }
    }

    pub fn limited_access_title(&self) -> &'static str { self.t("Acceso limitado", "Limited access") }
    pub fn limited_access_body(&self) -> &'static str {
        self.t(
            "Concede el acceso a los archivos para explorar, limpiar y buscar duplicados.",
            "Allow file access to browse, clean and find duplicates.",
        )
    }
    pub fn grant(&self) -> &'static str { self.t("Conceder", "Allow") }
    pub fn grant_access(&self) -> &'static str { self.t("Conceder acceso", "Allow access") }

    pub fn empty_folder_title(&self) -> &'static str { self.t("Carpeta vacía", "Empty folder") }
    pub fn empty_folder_sub(&self) -> &'static str { self.t("No hay nada que mostrar aquí.", "Nothing to show here.") }
    pub fn no_results_title(&self) -> &'static str { self.t("Sin resultados", "No results") }
    pub fn compress(&self) -> &'static str { self.t("Comprimir", "Compress") }
    pub fn extract_here(&self) -> &'static str { self.t("Extraer aquí", "Extract here") }
    pub fn password_opt(&self) -> &'static str { self.t("Contraseña (opcional)", "Password (optional)") }
    pub fn password(&self) -> &'static str { self.t("Contraseña", "Password") }

    pub fn clean_title(&self) -> &'static str { self.t("Limpiar el almacenamiento", "Clean storage") }
    pub fn clean_hero_title(&self) -> &'static str { self.t("Haz espacio", "Make room") }
    pub fn clean_hero_sub(&self) -> &'static str {
        self.t(
            "Abrimos cada cajón de tu teléfono y tú decides qué sacar.",
            "We open every drawer on your phone and you choose what to clear.",
        )
    }
    pub fn analyze(&self) -> &'static str { self.t("Analizar", "Analyze") }
    pub fn analyze_again(&self) -> &'static str { self.t("Analizar de nuevo", "Scan again") }
    pub fn analyzing(&self) -> &'static str { self.t("Analizando...", "Analyzing...") }
    pub fn clean_now(&self) -> &'static str { self.t("Limpiar seleccionado", "Clean selected") }
    pub fn reclaimable(&self) -> &'static str { self.t("Espacio recuperable", "Reclaimable space") }
    pub fn safety_label(&self, s: CleanSafety) -> &'static str {
        match s {
            CleanSafety::Safe => self.t("Seguro", "Safe"),
            CleanSafety::Review => self.t("Revisar", "Review"),
        }
    }
    pub fn clean_cat_name(&self, c: CleanCat) -> &'static str {
        match c {
            CleanCat::Temp => self.t("Miniaturas y temporales", "Thumbnails & temp files"),
            CleanCat::Empty => self.t("Carpetas vacías", "Empty folders"),
            CleanCat::Apks => self.t("APK sobrantes", "Leftover APKs"),
            CleanCat::Downloads => self.t("Descargas", "Downloads"),
            CleanCat::Duplicates => self.t("Archivos duplicados", "Duplicate files"),
        }
    }
    pub fn clean_cat_desc(&self, c: CleanCat) -> &'static str {
        match c {
            CleanCat::Temp => self.t(
                "Carpetas de miniaturas y archivos temporales o de descargas incompletas.",
                "Thumbnail caches and incomplete temporary files.",
            ),
            CleanCat::Empty => self.t(
                "Carpetas sin ningún archivo dentro. Se protegen las carpetas del sistema.",
                "Folders with nothing inside. System folders are protected.",
            ),
            CleanCat::Apks => self.t(
                "Instaladores de apps guardados en tu almacenamiento.",
                "App installers stored in your storage.",
            ),
            CleanCat::Downloads => self.t(
                "Todo lo que hay en la carpeta Descargas. Revisa antes de eliminar.",
                "Everything in your Downloads folder. Check before deleting.",
            ),
            CleanCat::Duplicates => self.t(
                "Copias idénticas por tamaño, huella parcial y SHA-256.",
                "Exact copies verified by size, partial hash and SHA-256.",
            ),
        }
    }

    pub fn tools(&self) -> &'static str { self.t("Herramientas", "Tools") }
    pub fn app_cache(&self) -> &'static str { self.t("Caché de apps", "App cache") }
    pub fn app_cache_sub(&self) -> &'static str {
        self.t(
            "La parte que Android deja borrar al instante.",
            "System cache Android lets you clear at once.",
        )
    }
    pub fn clear_cache_btn(&self) -> &'static str { self.t("Borrar caché ahora", "Clear cache now") }

    pub fn duplicates(&self) -> &'static str { self.t("Duplicados", "Duplicates") }
    pub fn duplicates_sub(&self) -> &'static str { self.t("Encuentra archivos repetidos", "Find repeated files") }
    pub fn large_files(&self) -> &'static str { self.t("Archivos grandes", "Large files") }
    pub fn large_files_sub(&self) -> &'static str { self.t("Los que más espacio ocupan", "Files taking the most space") }
    pub fn similar_photos(&self) -> &'static str { self.t("Fotos parecidas", "Similar photos") }
    pub fn similar_photos_sub(&self) -> &'static str { self.t("Ráfagas y copias casi iguales", "Bursts and near-duplicate shots") }
    pub fn whatsapp_clean(&self) -> &'static str { self.t("Limpiar WhatsApp", "Clean WhatsApp") }
    pub fn whatsapp_sub(&self) -> &'static str { self.t("Fotos, vídeos, audios y estados recibidos", "Received photos, videos, audio and statuses") }
    pub fn app_usage(&self) -> &'static str { self.t("Uso por app", "App usage") }
    pub fn app_usage_sub(&self) -> &'static str { self.t("Cuánto ocupa cada app y cuáles no usas", "Size per app and unused apps") }
    pub fn trash(&self) -> &'static str { self.t("Papelera", "Trash") }
    pub fn trash_sub(&self) -> &'static str { self.t("Restaura o elimina para siempre", "Restore or delete forever") }
    pub fn recover(&self) -> &'static str { self.t("Recuperar archivos", "Recover files") }
    pub fn recover_sub(&self) -> &'static str { self.t("Imágenes, videos, documentos y APK borrados", "Deleted photos, videos, docs and APKs") }
    pub fn shred(&self) -> &'static str { self.t("Borrado seguro", "Secure erase") }
    pub fn shred_sub(&self) -> &'static str { self.t("Elimina archivos sin posibilidad de recuperarlos", "Overwrite files beyond recovery") }

    pub fn wa_type_name(&self, w: WaType) -> &'static str {
        match w {
            WaType::Photos => self.t("Fotos", "Photos"),
            WaType::Videos => self.t("Vídeos", "Videos"),
            WaType::VoiceNotes => self.t("Notas de voz", "Voice notes"),
            WaType::Audio => self.t("Audios", "Audio"),
            WaType::Documents => self.t("Documentos", "Documents"),
            WaType::Gifs => "GIFs",
            WaType::Stickers => "Stickers",
            WaType::Statuses => self.t("Estados vistos", "Viewed statuses"),
            WaType::Sent => self.t("Enviados por ti", "Sent by you"),
        }
    }

    pub fn theme_label(&self, t: ThemePref) -> &'static str {
        match t {
            ThemePref::System => self.t("Sistema", "System"),
            ThemePref::Light => self.t("Claro", "Light"),
            ThemePref::Dark => self.t("Oscuro", "Dark"),
        }
    }

    pub fn lang_label(&self, l: LangPref) -> &'static str {
        match l {
            LangPref::System => self.t("Sistema", "System"),
            LangPref::Es => "Español",
            LangPref::En => "English",
        }
    }
}
