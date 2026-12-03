use crate::utils::FileCategory;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Es,
    En,
}

impl Lang {
    pub fn toggle(self) -> Self {
        match self {
            Self::Es => Self::En,
            Self::En => Self::Es,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Es => "ES",
            Self::En => "EN",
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

    fn t(&self, es: &'static str, en: &'static str) -> &'static str {
        match self.lang {
            Lang::Es => es,
            Lang::En => en,
        }
    }

    pub fn app_subtitle(&self) -> &'static str {
        self.t(
            "Gestor de Disco, Basura y Duplicados",
            "Disk Analyzer, Cleaner & Duplicate Finder",
        )
    }

    pub fn tab_overview(&self) -> &'static str {
        self.t("Resumen", "Overview")
    }
    pub fn tab_analyzer(&self) -> &'static str {
        self.t("Analizador de Disco", "Disk Analyzer")
    }
    pub fn tab_cleaner(&self) -> &'static str {
        self.t("Limpiador de Basura", "Junk Cleaner")
    }
    pub fn tab_duplicates(&self) -> &'static str {
        self.t("Duplicados", "Duplicates")
    }
    pub fn tab_empty(&self) -> &'static str {
        self.t("Carpetas Vacías", "Empty Folders")
    }

    pub fn drives_title(&self) -> &'static str {
        self.t("Unidades y Almacenamiento", "Drives & Storage")
    }
    pub fn quick_actions(&self) -> &'static str {
        self.t("Herramientas Rápidas (Estilo 1-Clic)", "Quick Tools (1-Click Style)")
    }
    pub fn analyze_folder(&self) -> &'static str {
        self.t("Analizar Carpeta...", "Analyze Folder...")
    }
    pub fn scan(&self) -> &'static str {
        self.t("Analizar", "Scan")
    }
    pub fn stop(&self) -> &'static str {
        self.t("Detener", "Stop")
    }
    pub fn scanning(&self) -> &'static str {
        self.t("Escaneando...", "Scanning...")
    }
    pub fn ready(&self) -> &'static str {
        self.t("Listo", "Ready")
    }
    pub fn refresh(&self) -> &'static str {
        self.t("Actualizar", "Refresh")
    }
    pub fn browse(&self) -> &'static str {
        self.t("Elegir carpeta", "Browse")
    }
    pub fn stay_on_fs(&self) -> &'static str {
        self.t(
            "No cruzar otros montajes/nube",
            "Stay on same filesystem",
        )
    }
    pub fn folders_tree(&self) -> &'static str {
        self.t("Árbol de Carpetas", "Folder Tree")
    }
    pub fn view_contents(&self) -> &'static str {
        self.t("Contenido", "Contents")
    }
    pub fn view_largest(&self) -> &'static str {
        self.t("Top Archivos Grandes", "Top Largest Files")
    }
    pub fn view_types(&self) -> &'static str {
        self.t("Tipos de Archivo", "File Types")
    }

    pub fn col_name(&self) -> &'static str {
        self.t("Nombre", "Name")
    }
    pub fn col_size(&self) -> &'static str {
        self.t("Tamaño", "Size")
    }
    pub fn col_percent(&self) -> &'static str {
        self.t("% Uso", "% Used")
    }
    pub fn col_files(&self) -> &'static str {
        self.t("Archivos", "Files")
    }
    pub fn col_folders(&self) -> &'static str {
        self.t("Carpetas", "Folders")
    }
    pub fn col_modified(&self) -> &'static str {
        self.t("Modificado", "Modified")
    }
    pub fn col_path(&self) -> &'static str {
        self.t("Ruta", "Path")
    }
    pub fn col_actions(&self) -> &'static str {
        self.t("Acciones", "Actions")
    }

    pub fn open_location(&self) -> &'static str {
        self.t("Abrir ubicación", "Open location")
    }
    pub fn copy_path(&self) -> &'static str {
        self.t("Copiar ruta", "Copy path")
    }
    pub fn move_to_trash(&self) -> &'static str {
        self.t("Papelera", "Trash")
    }
    pub fn delete_perm(&self) -> &'static str {
        self.t("Borrar", "Delete")
    }
    pub fn clean_selected(&self) -> &'static str {
        self.t("Limpiar seleccionados", "Clean Selected")
    }
    pub fn select_all(&self) -> &'static str {
        self.t("Todo", "All")
    }
    pub fn select_none(&self) -> &'static str {
        self.t("Nada", "None")
    }
    pub fn smart_select(&self) -> &'static str {
        self.t("Selección inteligente", "Smart Select")
    }

    pub fn junk_categories(&self) -> &'static str {
        self.t("Categorías de Temporales y Basura", "Junk & Temporary Categories")
    }
    pub fn junk_detected(&self) -> &'static str {
        self.t("Archivos detectados", "Detected Files")
    }
    pub fn safety_safe(&self) -> &'static str {
        self.t("SEGURO", "SAFE")
    }
    pub fn safety_recache(&self) -> &'static str {
        self.t("RECACHÉ", "REBUILD")
    }
    pub fn safety_review(&self) -> &'static str {
        self.t("REVISAR", "REVIEW")
    }

    pub fn min_size(&self) -> &'static str {
        self.t("Tamaño mín.", "Min size")
    }
    pub fn dup_groups(&self) -> &'static str {
        self.t("Grupos duplicados", "Duplicate groups")
    }
    pub fn wasted_space(&self) -> &'static str {
        self.t("Espacio recuperable", "Reclaimable space")
    }

    pub fn confirm_delete_title(&self) -> &'static str {
        self.t("Confirmar eliminación", "Confirm Deletion")
    }
    pub fn cancel(&self) -> &'static str {
        self.t("Cancelar", "Cancel")
    }
    pub fn confirm(&self) -> &'static str {
        self.t("Confirmar", "Confirm")
    }

    pub fn category_name(&self, cat: FileCategory) -> &'static str {
        match cat {
            FileCategory::Videos => self.t("Videos", "Videos"),
            FileCategory::Audio => self.t("Audio / Música", "Audio / Music"),
            FileCategory::Images => self.t("Imágenes", "Images"),
            FileCategory::Archives => self.t("Comprimidos / ROMs / ISOs", "Archives / ROMs / ISOs"),
            FileCategory::Documents => self.t("Documentos", "Documents"),
            FileCategory::ExecutablesGames => {
                self.t("Juegos / Ejecutables / VMs", "Games / Binaries / VMs")
            }
            FileCategory::CodeData => self.t("Código y Datos", "Code & Data"),
            FileCategory::TempLogs => self.t("Temporales y Logs", "Temp & Logs"),
            FileCategory::Other => self.t("Otros", "Other"),
        }
    }
}
