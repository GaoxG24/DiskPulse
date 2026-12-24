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

    pub fn t(&self, es: &'static str, en: &'static str) -> &'static str {
        match self.lang {
            Lang::Es => es,
            Lang::En => en,
        }
    }

    pub fn tab_explorer(&self) -> &'static str {
        self.t("Explorador", "Explorer")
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

    pub fn this_pc(&self) -> &'static str {
        self.t("Este equipo", "This PC")
    }
    pub fn quick_access(&self) -> &'static str {
        self.t("Acceso rápido", "Quick Access")
    }
    pub fn drives_title(&self) -> &'static str {
        self.t("Dispositivos y unidades", "Devices and drives")
    }
    pub fn tools_title(&self) -> &'static str {
        self.t("Herramientas", "Tools")
    }

    pub fn back(&self) -> &'static str {
        self.t("Atrás", "Back")
    }
    pub fn forward(&self) -> &'static str {
        self.t("Adelante", "Forward")
    }
    pub fn up(&self) -> &'static str {
        self.t("Subir", "Up")
    }
    pub fn refresh(&self) -> &'static str {
        self.t("Actualizar", "Refresh")
    }
    pub fn browse(&self) -> &'static str {
        self.t("Elegir carpeta", "Browse")
    }
    pub fn new_folder(&self) -> &'static str {
        self.t("Nueva carpeta", "New folder")
    }
    pub fn copy(&self) -> &'static str {
        self.t("Copiar", "Copy")
    }
    pub fn cut(&self) -> &'static str {
        self.t("Cortar", "Cut")
    }
    pub fn paste(&self) -> &'static str {
        self.t("Pegar", "Paste")
    }
    pub fn rename(&self) -> &'static str {
        self.t("Renombrar", "Rename")
    }
    pub fn open(&self) -> &'static str {
        self.t("Abrir", "Open")
    }
    pub fn open_system(&self) -> &'static str {
        self.t("Abrir en sistema", "Open in OS")
    }
    pub fn copy_path(&self) -> &'static str {
        self.t("Copiar ruta", "Copy path")
    }
    pub fn properties(&self) -> &'static str {
        self.t("Propiedades", "Properties")
    }
    pub fn move_to_trash(&self) -> &'static str {
        self.t("Papelera", "Trash")
    }
    pub fn delete_perm(&self) -> &'static str {
        self.t("Eliminar", "Delete")
    }
    pub fn calc_sizes(&self) -> &'static str {
        self.t("Calcular tamaños", "Analyze sizes")
    }
    pub fn stop(&self) -> &'static str {
        self.t("Detener", "Stop")
    }
    pub fn scan(&self) -> &'static str {
        self.t("Analizar", "Scan")
    }
    pub fn scanning(&self) -> &'static str {
        self.t("Analizando...", "Scanning...")
    }
    pub fn stay_on_fs(&self) -> &'static str {
        self.t("No cruzar montajes/nube", "Stay on filesystem")
    }

    pub fn view_contents(&self) -> &'static str {
        self.t("Contenido", "Contents")
    }
    pub fn view_largest(&self) -> &'static str {
        self.t("Top Archivos Grandes", "Largest Files")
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
    pub fn col_type(&self) -> &'static str {
        self.t("Tipo", "Type")
    }
    pub fn col_modified(&self) -> &'static str {
        self.t("Fecha de modificación", "Date modified")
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

    pub fn junk_categories(&self) -> &'static str {
        self.t("Categorías de Temporales y Basura", "Junk & Temp Categories")
    }
    pub fn junk_detected(&self) -> &'static str {
        self.t("Elementos detectados", "Detected Items")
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
        self.t("Recuperable", "Reclaimable")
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
    pub fn close(&self) -> &'static str {
        self.t("Cerrar", "Close")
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

    pub fn tab_software(&self) -> &'static str {
        self.t("Software", "Software")
    }
    pub fn tab_transfer(&self) -> &'static str {
        self.t("Transferir", "Share")
    }
    pub fn ram_system(&self) -> &'static str {
        self.t("Memoria RAM", "System RAM")
    }
    pub fn preview_title(&self) -> &'static str {
        self.t("Vista previa", "Preview")
    }
    pub fn apps_with_window(&self) -> &'static str {
        self.t("Apps (con interfaz)", "Desktop Apps")
    }
    pub fn all_packages(&self) -> &'static str {
        self.t("Todos los paquetes", "All Packages")
    }
    pub fn search_apps(&self) -> &'static str {
        self.t("Buscar programa o editor...", "Search app or publisher...")
    }
    pub fn open_folder(&self) -> &'static str {
        self.t("Abrir carpeta", "Open folder")
    }
    pub fn uninstall(&self) -> &'static str {
        self.t("Desinstalar", "Uninstall")
    }
    pub fn uninstall_confirm(&self) -> &'static str {
        self.t(
            "Se lanzará el desinstalador nativo del sistema para esta aplicación.",
            "This will launch the system's native uninstaller for this application.",
        )
    }
}
