//! The two bars above the table. The first holds the selection, the comparison and the two ways
//! of removing files; the second holds the buttons that open the popups.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::h_flex;
use gpui_kit::{AnyElement, Context, IntoElement, ParentElement as _, Styled as _, div, px};

use super::tool_view::{Removal, ToolView};
use crate::dialogs::Popup;
use crate::flk;
use crate::i18n::LANGUAGE_LOADER;
use crate::tabs::ActiveTab;

/// A ghost button of the second bar. The label is looked up when the bar is drawn, so a change
/// of the language shows.
struct PopupButton(&'static str, Popup);

/// Opens a popup for the view behind a button.
fn popup_button(_view: &ToolView, id: impl Into<gpui_kit::ElementId>, label: String, popup: Popup, cx: &Context<ToolView>) -> AnyElement {
    let weak = cx.weak_entity();
    Button::new(id)
        .ghost()
        .label(label)
        .on_click(move |_, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App| crate::dialogs::open(popup, String::new(), &weak, window, cx))
        .into_any_element()
}

/// The popups a button opens for the tool: renaming for the two tools that suggest a new name,
/// and the video actions for the video optimizer in its mode of the settings.
fn tool_buttons(view: &ToolView, cx: &Context<ToolView>) -> Vec<AnyElement> {
    let rename = |popup| popup_button(view, "popup-rename-tool", LANGUAGE_LOADER.get("rename_button"), popup, cx);
    match view.tab {
        ActiveTab::BadNames => vec![rename(Popup::RenameBadFileNames)],
        ActiveTab::BadExtensions => vec![rename(Popup::RenameBadExtensions)],
        ActiveTab::ExifRemover => vec![popup_button(
            view,
            "popup-clean-exif",
            LANGUAGE_LOADER.get("popup_clean_exif_button_text"),
            Popup::CleanExif,
            cx,
        )],
        ActiveTab::VideoOptimizer => {
            let crop = view.context.settings.video_optimizer_mode == "crop";
            vec![popup_button(
                view,
                "popup-video-action",
                LANGUAGE_LOADER.get(if crop { "crop_videos_text" } else { "crop_reencode_video_text" }),
                if crop { Popup::CropVideo } else { Popup::OptimizeVideo },
                cx,
            )]
        }
        _ => vec![rename(Popup::RenameFile)],
    }
}

/// Both bars.
pub fn bars(view: &ToolView, cx: &Context<ToolView>) -> impl IntoElement {
    let weak = cx.weak_entity();
    let remove = |removal: Removal| {
        let weak = weak.clone();
        move |_: &gpui_kit::ClickEvent, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
            crate::dialogs::open(
                match removal {
                    Removal::Delete => Popup::Delete,
                    Removal::Trash => Popup::Trash,
                },
                String::new(),
                &weak,
                window,
                cx,
            );
        }
    };
    let top = h_flex()
        .w_full()
        .min_w_0()
        .flex_wrap()
        .flex_shrink_0()
        .items_center()
        .gap(px(8.))
        .px(px(12.))
        .py(px(4.))
        .child(
            Button::new("select-all")
                .ghost()
                .label(flk!("selection_all"))
                .on_click(cx.listener(|view, _, _, cx| view.set_all(true, cx))),
        )
        .child(
            Button::new("deselect-all")
                .ghost()
                .label(flk!("selection_deselect_all"))
                .on_click(cx.listener(|view, _, _, cx| view.set_all(false, cx))),
        )
        .children(view.play_buttons(cx))
        .children((view.tab == ActiveTab::SimilarImages && view.compare.is_none()).then(|| {
            Button::new("compare")
                .ghost()
                .label(flk!("compare_button"))
                .on_click(cx.listener(|view, _, _, cx| view.open_compare(cx)))
                .into_any_element()
        }))
        .child(div().flex_1())
        .child(Button::new("delete").danger().label(flk!("delete_button")).on_click(remove(Removal::Delete)))
        .child(Button::new("trash").label(flk!("trash_button")).on_click(remove(Removal::Trash)));

    let popups = [
        PopupButton("select_button", Popup::SelectResults),
        PopupButton("selection_custom_select_unselect", Popup::CustomSelect),
        PopupButton("sort_button", Popup::Sort),
        PopupButton("save_button", Popup::Save),
        PopupButton("move_button", Popup::MoveFolders),
        PopupButton("popup_new_directories_button", Popup::NewDirectories),
        PopupButton("settings_clean_cache_button_text", Popup::CleanCache),
        PopupButton("context_menu_remove_from_results_text", Popup::ActionConfirm),
        PopupButton("popup_tool_settings_title", Popup::ToolSettings),
        PopupButton("help_title", Popup::Help),
        PopupButton("other_apps", Popup::OtherApps),
    ];

    // What the tool can do stands before the popups every tool has.
    let mut buttons = tool_buttons(view, cx);
    buttons.extend(
        popups
            .iter()
            .enumerate()
            .map(|(index, PopupButton(key, popup))| popup_button(view, ("popup", index), LANGUAGE_LOADER.get(key), *popup, cx)),
    );
    let bottom = h_flex()
        .w_full()
        .flex_shrink_0()
        .flex_wrap()
        .items_center()
        .gap(px(2.))
        .px(px(12.))
        .pb(px(4.))
        .children(buttons);
    gpui_kit::component::v_flex().w_full().flex_shrink_0().child(top).child(bottom)
}
