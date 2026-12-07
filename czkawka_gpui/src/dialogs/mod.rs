//! The popups of the tool view. Krokiet has twenty popups; each has a counterpart here, built
//! on one frame: a title, sentences, a text field and buttons.
//!
//! A dialog holds no state of its own. Its buttons hand an [`Action`] to the tool view that
//! opened it, which runs the rule or the file operation and reports what was done.

pub mod export;
pub mod frame;
pub mod rules;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_rules;

use std::path::PathBuf;

use frame::Frame;
use gpui_kit::{App, Window};
use rules::{Rule, rules};

use crate::flk;
use crate::shell::tool_actions::run_action;
use crate::shell::tool_view::{Removal, ToolView};
use crate::sort::Order;

/// What a dialog button asks the tool view to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Takes every row out of the list; the files stay.
    ClearResults,
    CleanCache,
    /// Removes the EXIF tags of the ticked files.
    CleanExif,
    /// Crops the black bars of the videos; the core crops every video it found.
    CropVideo,
    /// Ticks or clears the rows that match the filter text.
    Filter(bool),
    /// Renames the ticked files as the New Name or the Proper Extension column says.
    RenameTicked,
    /// Renames the first ticked file to the typed name.
    RenameOne,
    /// Moves the ticked files into the typed folder.
    Move,
    /// Creates the typed folders, one per line.
    CreateDirectories,
    /// Writes the result of the last scan into the typed folder.
    Export,
    Remove(Removal),
    Select(Rule),
    Sort(usize, Order),
    /// Makes the ticked videos smaller.
    ReencodeVideo,
}

/// The twenty popups of Krokiet, by their `.slint` file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Popup {
    ActionConfirm,
    CleanCache,
    CleanExif,
    CropVideo,
    CustomSelect,
    Delete,
    Error,
    Help,
    MoveFolders,
    NewDirectories,
    OptimizeVideo,
    OtherApps,
    RenameBadExtensions,
    RenameBadFileNames,
    RenameFile,
    Save,
    SelectResults,
    Sort,
    ToolSettings,
    Trash,
}

impl Popup {
    /// Every popup, in the order of the list above.
    pub const ALL: [Self; 20] = [
        Self::ActionConfirm,
        Self::CleanCache,
        Self::CleanExif,
        Self::CropVideo,
        Self::CustomSelect,
        Self::Delete,
        Self::Error,
        Self::Help,
        Self::MoveFolders,
        Self::NewDirectories,
        Self::OptimizeVideo,
        Self::OtherApps,
        Self::RenameBadExtensions,
        Self::RenameBadFileNames,
        Self::RenameFile,
        Self::Save,
        Self::SelectResults,
        Self::Sort,
        Self::ToolSettings,
        Self::Trash,
    ];

    /// The name of the `.slint` file of the popup in Krokiet.
    #[must_use]
    pub fn slint_file(self) -> &'static str {
        match self {
            Self::ActionConfirm => "popup_action_confirm",
            Self::CleanCache => "popup_clean_cache",
            Self::CleanExif => "popup_clean_exif",
            Self::CropVideo => "popup_crop_video",
            Self::CustomSelect => "popup_custom_select",
            Self::Delete => "popup_delete",
            Self::Error => "popup_error",
            Self::Help => "popup_help",
            Self::MoveFolders => "popup_move_folders",
            Self::NewDirectories => "popup_new_directories",
            Self::OptimizeVideo => "popup_optimize",
            Self::OtherApps => "popup_other_apps",
            Self::RenameBadExtensions => "popup_rename_bad_extensions",
            Self::RenameBadFileNames => "popup_rename_bad_file_names",
            Self::RenameFile => "popup_rename_file",
            Self::Save => "popup_save",
            Self::SelectResults => "popup_select_results",
            Self::Sort => "popup_sort",
            Self::ToolSettings => "popup_tool_settings",
            Self::Trash => "popup_trash",
        }
    }

    /// The popup whose `.slint` file is named `name`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|popup| popup.slint_file() == name || popup.slint_file().trim_start_matches("popup_") == name)
    }

    /// The Fluent key of the popup's title.
    #[must_use]
    pub fn title_key(self) -> &'static str {
        match self {
            Self::ActionConfirm => "context_menu_remove_from_results_text",
            Self::CleanCache => "popup_clean_cache_title_text",
            Self::CleanExif => "tool_exif_remover",
            Self::CropVideo => "crop_videos_text",
            Self::CustomSelect => "popup_custom_select_title_text",
            Self::Delete => "delete_button",
            Self::Error => "popup_error_title",
            Self::Help => "help_title",
            Self::MoveFolders => "popup_move_title",
            Self::NewDirectories => "popup_new_paths_title",
            Self::OptimizeVideo => "crop_reencode_video_text",
            Self::OtherApps => "other_apps_title",
            Self::RenameBadExtensions | Self::RenameBadFileNames => "popup_rename_title",
            Self::RenameFile => "popup_rename_single_title",
            Self::Save => "popup_save_title",
            Self::SelectResults => "select_button",
            Self::Sort => "sort_button",
            Self::ToolSettings => "popup_tool_settings_title",
            Self::Trash => "trash_button",
        }
    }
}

/// Shows a message as the error popup.
pub fn error(message: impl Into<gpui_kit::SharedString>, window: &mut Window, cx: &mut App) {
    Frame::new(flk!("popup_error_title")).paragraph(message).close(flk!("ok_button")).open(window, cx);
}

/// Opens `popup` for the tool view. `text` is the message of the error popup; the other popups
/// read what they need from the view.
pub fn open(popup: Popup, text: String, view: &gpui_kit::WeakEntity<ToolView>, window: &mut Window, cx: &mut App) {
    let Some(entity) = view.upgrade() else {
        return;
    };
    let facts = Facts::of(entity.read(cx));
    open_with(popup, text, facts, view, window, cx);
}

/// Same as [`open`], for a view that is already borrowed, for example right after it was drawn.
pub fn open_for(popup: Popup, text: String, tool: &ToolView, view: &gpui_kit::WeakEntity<ToolView>, window: &mut Window, cx: &mut App) {
    open_with(popup, text, Facts::of(tool), view, window, cx);
}

/// What the popups ask of the tool view, read once so the view is not borrowed while a dialog opens.
struct Facts {
    count: usize,
    settings: crate::settings::model::SettingsCustom,
    first_ticked: String,
    columns: Vec<String>,
}

impl Facts {
    fn of(tool: &ToolView) -> Self {
        let tab = tool.tab;
        Self {
            count: tool.results.checked_count(),
            settings: tool.context.settings.clone(),
            first_ticked: crate::shell::tool_actions::first_ticked_name(&tool.results),
            columns: crate::columns::columns(tab)
                .into_iter()
                .skip(crate::columns::text_offset(tab))
                .map(crate::columns::header)
                .collect(),
        }
    }
}

fn open_with(popup: Popup, text: String, facts: Facts, view: &gpui_kit::WeakEntity<ToolView>, window: &mut Window, cx: &mut App) {
    let Facts {
        count,
        settings,
        first_ticked,
        columns,
    } = facts;
    let title = crate::i18n::LANGUAGE_LOADER.get(popup.title_key());
    let run = |action: Action| {
        let weak = view.clone();
        move |answer: Option<&str>, window: &mut Window, cx: &mut App| run_action(action, answer, &weak, window, cx)
    };
    let selected = flk!("rust_delete_confirmation_number_simple", items = count);
    let mut field = |text: &str| frame::field(window, cx, text);
    let frame = match popup {
        Popup::ActionConfirm => Frame::new(title)
            .paragraph(flk!("popup_remove_results_text"))
            .choice(flk!("ok_button"), run(Action::ClearResults))
            .close(flk!("cancel_button")),
        Popup::CleanCache => Frame::new(title)
            .paragraph(flk!("popup_clean_cache_confirmation_text"))
            .choice(flk!("ok_button"), run(Action::CleanCache))
            .close(flk!("cancel_button")),
        Popup::CleanExif => Frame::new(title)
            .paragraph(flk!("rust_clean_exif_confirmation"))
            .paragraph(flk!("rust_clean_exif_confirmation_number_simple", items = count))
            .danger(flk!("ok_button"), run(Action::CleanExif))
            .close(flk!("cancel_button")),
        Popup::CropVideo => Frame::new(title)
            .paragraph(flk!("crop_video_confirmation_text"))
            .paragraph(flk!("rust_optimize_video_confirmation_number_simple", items = count))
            .danger(flk!("ok_button"), run(Action::CropVideo))
            .close(flk!("cancel_button")),
        Popup::CustomSelect => {
            let state = field("");
            Frame::new(title)
                .paragraph(flk!("popup_custom_hint_str_text"))
                .paragraph(flk!("popup_custom_hint_int_text"))
                .field(state)
                .close(flk!("cancel_button"))
                .choice(flk!("popup_custom_unselect_button_text"), run(Action::Filter(false)))
                .choice(flk!("popup_custom_select_button_text"), run(Action::Filter(true)))
        }
        Popup::Delete => Frame::new(title)
            .paragraph(flk!("rust_delete_confirmation"))
            .paragraph(flk!("rust_delete_confirmation_number_simple", items = count))
            .danger(flk!("ok_button"), run(Action::Remove(Removal::Delete)))
            .close(flk!("cancel_button")),
        Popup::Error => Frame::new(title).paragraph(text).close(flk!("ok_button")),
        Popup::Help => Frame::new(title)
            .paragraph(flk!("help_getting_started_quick_start_b2"))
            .paragraph(flk!("help_getting_started_quick_start_b3"))
            .paragraph(flk!("help_getting_started_quick_start_b4"))
            .paragraph(flk!("help_getting_started_quick_start_b5"))
            .close(flk!("ok_button")),
        Popup::MoveFolders => Frame::new(title)
            .paragraph(flk!("move_confirmation_text"))
            .paragraph(selected)
            .field(field(""))
            .choice(flk!("move_button"), run(Action::Move))
            .close(flk!("cancel_button")),
        Popup::NewDirectories => Frame::new(title)
            .field(field(""))
            .choice(flk!("ok_button"), run(Action::CreateDirectories))
            .close(flk!("cancel_button")),
        Popup::OptimizeVideo => Frame::new(title)
            .paragraph(flk!("optimize_confirmation_text"))
            .paragraph(flk!("rust_optimize_video_confirmation_number_simple", items = count))
            .danger(flk!("ok_button"), run(Action::ReencodeVideo))
            .close(flk!("cancel_button")),
        Popup::OtherApps => Frame::new(title)
            .paragraph(flk!("other_apps_open_source_note"))
            .paragraph(flk!("other_apps_szyszka_desc"))
            .paragraph(flk!("other_apps_mykrut_desc"))
            .paragraph(flk!("other_apps_dcmki_viewer_desc"))
            .paragraph(flk!("other_apps_video_thumbnailer_desc"))
            .paragraph(flk!("other_apps_space_finder_desc"))
            .paragraph(flk!("other_apps_system_info_collector_desc"))
            .close(flk!("ok_button")),
        Popup::RenameBadExtensions | Popup::RenameBadFileNames => Frame::new(title)
            .paragraph(flk!("rename_confirmation_text"))
            .paragraph(flk!("rust_rename_confirmation_number_simple", items = count))
            .choice(flk!("ok_button"), run(Action::RenameTicked))
            .close(flk!("cancel_button")),
        Popup::RenameFile => {
            let state = field(&first_ticked);
            Frame::new(title)
                .field(state)
                .choice(flk!("ok_button"), run(Action::RenameOne))
                .close(flk!("cancel_button"))
        }
        Popup::Save => Frame::new(title)
            .paragraph(flk!("popup_save_message"))
            .field(field(""))
            .choice(flk!("save_button"), run(Action::Export))
            .close(flk!("cancel_button")),
        Popup::SelectResults => rules()
            .into_iter()
            .fold(Frame::new(title), |frame, rule| {
                frame.choice(crate::i18n::LANGUAGE_LOADER.get(rule.title_key()), run(Action::Select(rule)))
            })
            .close(flk!("cancel_button")),
        Popup::Sort => {
            let frame = columns.iter().enumerate().fold(Frame::new(title), |frame, (index, column)| {
                let (down, up) = (format!("{column} ↓"), format!("{column} ↑"));
                frame
                    .choice(down, run(Action::Sort(index, Order::Descending)))
                    .choice(up, run(Action::Sort(index, Order::Ascending)))
            });
            frame.close(flk!("cancel_button"))
        }
        Popup::ToolSettings => {
            let join = |paths: &[PathBuf]| paths.iter().map(|path| path.to_string_lossy().to_string()).collect::<Vec<_>>().join(", ");
            Frame::new(title)
                .paragraph(flk!("popup_tool_settings_text", included = join(&settings.included_paths)))
                .paragraph(flk!("popup_tool_settings_excluded_text", excluded = join(&settings.excluded_paths)))
                .close(flk!("ok_button"))
        }
        Popup::Trash => Frame::new(title)
            .paragraph(flk!("rust_trash_confirmation"))
            .paragraph(flk!("rust_trash_confirmation_number_simple", items = count))
            .danger(flk!("trash_button"), run(Action::Remove(Removal::Trash)))
            .close(flk!("cancel_button")),
    };
    frame.open(window, cx);
}
