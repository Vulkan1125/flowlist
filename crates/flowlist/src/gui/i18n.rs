//! Interface languages for the desktop window.
//!
//! The CLI, MCP server, quick-entry syntax and the on-disk library stay in
//! English; this module only localises what the GUI paints. A language is a
//! per-device session choice (see `session::Session::language`), falling back
//! to the system locale on a first launch. English remains the default
//! everywhere else, so existing sessions and GUI probes are unaffected.
//!
//! Adding a language: extend [`Language`], add a `const` row in [`strings`]
//! and teach [`perspective_label`] / [`priority_label`] the new row. Strings
//! not yet covered by a field keep rendering their English literal at the
//! call site until they are folded in here.

use flowlist_core::model::{BuiltinPerspective, Priority};

use super::FlowlistApp;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    PtBr,
}

impl Language {
    pub const ALL: [Language; 2] = [Language::English, Language::PtBr];

    pub fn slug(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::PtBr => "pt-br",
        }
    }

    pub fn from_slug(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "en" | "en-us" | "en-gb" => Some(Language::English),
            "pt" | "pt-br" => Some(Language::PtBr),
            _ => None,
        }
    }

    /// The language's own name for itself, shown the same way in every
    /// language so the choice is findable before it is understood.
    pub fn endonym(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::PtBr => "Português (Brasil)",
        }
    }

    /// First-launch guess from the usual locale variables. GUI launches from
    /// Finder may carry none of them; the Settings picker is the guarantee.
    pub fn system() -> Self {
        for key in ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"] {
            if let Ok(value) = std::env::var(key) {
                let value = value.trim().to_ascii_lowercase();
                if value.starts_with("pt") {
                    return Language::PtBr;
                }
                if value.starts_with("en") {
                    return Language::English;
                }
            }
        }
        Language::English
    }
}

/// Every painted string the GUI has folded into the catalogue so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strings {
    pub perspectives: &'static str,
    pub priorities: &'static str,
    pub saved: &'static str,
    pub reports: &'static str,
    pub boards: &'static str,
    pub library: &'static str,
    pub tags: &'static str,
    pub general: &'static str,
    pub geotags: &'static str,
    pub no_tags_yet: &'static str,
    pub add_task: &'static str,
    pub search_tasks: &'static str,
    pub settings: &'static str,
    pub help: &'static str,
    pub keyboard_help: &'static str,
    pub light_appearance: &'static str,
    pub dark_appearance: &'static str,
    pub appearance: &'static str,
    pub language: &'static str,
    pub available_only: &'static str,
    pub view_chip: &'static str,
    pub priority_chip: &'static str,
    pub add_task_placeholder: &'static str,
    pub inbox_zero: &'static str,
    pub nothing_captured: &'static str,
    pub no_tasks_yet: &'static str,
    pub inspector: &'static str,
    pub nothing_selected: &'static str,
    pub select_a_task: &'static str,
    pub new_project: &'static str,
    pub new_folder: &'static str,
    pub new_tag: &'static str,
    pub new_view: &'static str,
    pub new_board: &'static str,
    pub no_transparency: &'static str,
    pub no_transparency_hint: &'static str,
}

const ENGLISH: Strings = Strings {
    perspectives: "PERSPECTIVES",
    priorities: "PRIORITIES",
    saved: "SAVED",
    reports: "REPORTS",
    boards: "BOARDS",
    library: "LIBRARY",
    tags: "TAGS",
    general: "GENERAL",
    geotags: "GEOTAGS",
    no_tags_yet: "No tags yet — add one with #tag in quick entry.",
    add_task: "Add task",
    search_tasks: "Search tasks",
    settings: "Settings",
    help: "Help",
    keyboard_help: "Keyboard and mouse help",
    light_appearance: "Light appearance",
    dark_appearance: "Dark appearance",
    appearance: "Appearance",
    language: "Language",
    available_only: "Available",
    view_chip: "View",
    priority_chip: "Priority",
    add_task_placeholder: "Add a task…  #tag  ::Project  due:tomorrow  est:15m",
    inbox_zero: "Inbox zero",
    nothing_captured: "Nothing captured.",
    no_tasks_yet: "No tasks yet",
    inspector: "INSPECTOR",
    nothing_selected: "Nothing selected",
    select_a_task: "Select a task.",
    new_project: "Project",
    new_folder: "Folder",
    new_tag: "Tag",
    new_view: "View",
    new_board: "Board",
    no_transparency: "No transparency",
    no_transparency_hint: "Solid window chrome, no desktop blur. Applies immediately.",
};

const PT_BR: Strings = Strings {
    perspectives: "PERSPECTIVAS",
    priorities: "PRIORIDADES",
    saved: "SALVAS",
    reports: "RELATÓRIOS",
    boards: "QUADROS",
    library: "BIBLIOTECA",
    tags: "ETIQUETAS",
    general: "GERAL",
    geotags: "GEOLOCALIZAÇÃO",
    no_tags_yet: "Nenhuma etiqueta ainda — adicione com #tag na captura rápida.",
    add_task: "Adicionar tarefa",
    search_tasks: "Buscar tarefas",
    settings: "Ajustes",
    help: "Ajuda",
    keyboard_help: "Ajuda de teclado e mouse",
    light_appearance: "Aparência clara",
    dark_appearance: "Aparência escura",
    appearance: "Aparência",
    language: "Idioma",
    available_only: "Disponíveis",
    view_chip: "Ver",
    priority_chip: "Prioridade",
    add_task_placeholder: "Adicionar tarefa…  #tag  ::Project  due:tomorrow  est:15m",
    inbox_zero: "Caixa de Entrada zerada",
    nothing_captured: "Nada capturado.",
    no_tasks_yet: "Nenhuma tarefa ainda",
    inspector: "INSPETOR",
    nothing_selected: "Nada selecionado",
    select_a_task: "Selecione uma tarefa.",
    new_project: "Projeto",
    new_folder: "Pasta",
    new_tag: "Etiqueta",
    new_view: "Vista",
    new_board: "Quadro",
    no_transparency: "Sem transparência",
    no_transparency_hint: "Janela sólida, sem desfoque do fundo. Aplica na hora.",
};

pub fn strings(language: Language) -> Strings {
    match language {
        Language::English => ENGLISH,
        Language::PtBr => PT_BR,
    }
}

/// Display name for a built-in perspective. The core `label()` stays the
/// English source of truth for the CLI and storage-adjacent text.
pub fn perspective_label(language: Language, perspective: BuiltinPerspective) -> &'static str {
    match language {
        Language::English => perspective.label(),
        Language::PtBr => match perspective {
            BuiltinPerspective::Inbox => "Caixa de Entrada",
            BuiltinPerspective::Today => "Hoje",
            BuiltinPerspective::Projects => "Projetos",
            BuiltinPerspective::Forecast => "Previsão",
            BuiltinPerspective::Flagged => "Sinalizados",
            BuiltinPerspective::Review => "Revisão",
            BuiltinPerspective::Tags => "Etiquetas",
            BuiltinPerspective::Completed => "Concluídas",
            BuiltinPerspective::Archive => "Arquivo",
            BuiltinPerspective::Changed => "Alterações",
            BuiltinPerspective::Attachments => "Anexos",
            BuiltinPerspective::Fullscreen => "Tela cheia",
            BuiltinPerspective::Nearby => "Próximos",
            BuiltinPerspective::Trash => "Lixeira",
        },
    }
}

pub fn priority_label(language: Language, priority: Priority) -> &'static str {
    match language {
        Language::English => priority.label(),
        Language::PtBr => match priority {
            Priority::High => "Alta",
            Priority::Medium => "Média",
            Priority::Low => "Baixa",
        },
    }
}

impl FlowlistApp {
    pub(super) fn strings(&self) -> Strings {
        strings(self.language)
    }

    pub(super) fn perspective_label(&self, perspective: BuiltinPerspective) -> &'static str {
        perspective_label(self.language, perspective)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_round_trip_and_accept_regional_variants() {
        for language in Language::ALL {
            assert_eq!(Language::from_slug(language.slug()), Some(language));
        }
        assert_eq!(Language::from_slug("PT_BR"), Some(Language::PtBr));
        assert_eq!(Language::from_slug("pt"), Some(Language::PtBr));
        assert_eq!(Language::from_slug("fr"), None);
    }

    #[test]
    fn portuguese_row_is_not_empty_where_english_is_not() {
        assert_eq!(ENGLISH.add_task, "Add task");
        assert_eq!(PT_BR.add_task, "Adicionar tarefa");
        assert_eq!(
            perspective_label(Language::PtBr, BuiltinPerspective::Today),
            "Hoje"
        );
        assert_eq!(
            perspective_label(Language::English, BuiltinPerspective::Today),
            "Today"
        );
    }
}
