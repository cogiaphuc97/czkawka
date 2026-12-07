//! The common shape of every dialog: a title, a few sentences, optionally one text field, and
//! buttons that close the dialog and hand their answer to whoever opened it.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{WindowExt as _, h_flex, v_flex};
use gpui_kit::{App, AppContext as _, Entity, Focusable as _, IntoElement, ParentElement as _, SharedString, Styled as _, Window, div, px, rems};

/// What a button starts once the dialog closed. It gets the text of the field, when there is one.
pub type Answer = Rc<dyn Fn(Option<&str>, &mut Window, &mut App) + 'static>;

/// One button of a dialog. A button without an answer only closes the dialog.
struct Choice {
    label: SharedString,
    answer: Option<Answer>,
    danger: bool,
}

/// A sentence of the window's text size and line height.
pub fn paragraph(body: impl Into<SharedString>) -> impl IntoElement {
    div().line_height(rems(1.25)).child(body.into())
}

/// A dialog before it is opened.
pub struct Frame {
    title: SharedString,
    body: Vec<SharedString>,
    choices: Vec<Choice>,
    field: Option<Entity<InputState>>,
}

impl Frame {
    /// A dialog with a title.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            body: Vec::new(),
            choices: Vec::new(),
            field: None,
        }
    }

    /// Adds a sentence under the title.
    pub fn paragraph(mut self, body: impl Into<SharedString>) -> Self {
        self.body.push(body.into());
        self
    }

    /// Adds a button that closes the dialog.
    pub fn close(mut self, label: impl Into<SharedString>) -> Self {
        self.choices.push(Choice {
            label: label.into(),
            answer: None,
            danger: false,
        });
        self
    }

    /// Adds a button that closes the dialog and then runs `answer`.
    pub fn choice(mut self, label: impl Into<SharedString>, answer: impl Fn(Option<&str>, &mut Window, &mut App) + 'static) -> Self {
        self.choices.push(Choice {
            label: label.into(),
            answer: Some(Rc::new(answer)),
            danger: false,
        });
        self
    }

    /// Same as [`Self::choice`], for an action that destroys files.
    pub fn danger(self, label: impl Into<SharedString>, answer: impl Fn(Option<&str>, &mut Window, &mut App) + 'static) -> Self {
        let mut frame = self.choice(label, answer);
        if let Some(last) = frame.choices.last_mut() {
            last.danger = true;
        }
        frame
    }

    /// Adds the one text field, with a text already in it.
    pub fn field(mut self, state: Entity<InputState>) -> Self {
        self.field = Some(state);
        self
    }

    /// Opens the dialog over the window.
    pub fn open(self, window: &mut Window, cx: &mut App) {
        let title = self.title.clone();
        let body = self.body;
        let field = self.field;
        let choices = self.choices;
        // The field gets the focus when the dialog opens, not when the kit draws it again.
        let first = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false)
                && let Some(field) = &field
            {
                field.focus_handle(cx).focus(window, cx);
            }
            // Up to three answering buttons stand in the footer; more would not fit in one
            // row, so they go under the sentences and wrap, with the closing ones below.
            let wrapped = choices.iter().filter(|choice| choice.answer.is_some()).count() > 3;
            let (answers, closing) = choice_buttons(&choices, &field, wrapped);
            let mut content = v_flex().gap(px(8.)).children(body.iter().map(|text| paragraph(text.clone())));
            if let Some(field) = &field {
                content = content.child(Input::new(field));
            }
            let footer = if wrapped {
                content = content.child(h_flex().w_full().flex_wrap().gap(px(6.)).children(answers));
                closing
            } else {
                answers
            };
            dialog
                .title(title.clone())
                .w(px(560.))
                .close_button(false)
                .child(content)
                .footer(h_flex().w_full().justify_end().gap(px(8.)).children(footer))
        });
    }
}

/// The buttons that answer, and those that only close the dialog. When the answers wrap, the
/// closing ones are shown apart from them.
fn choice_buttons(choices: &[Choice], field: &Option<Entity<InputState>>, wrapped: bool) -> (Vec<gpui_kit::AnyElement>, Vec<gpui_kit::AnyElement>) {
    let mut answers = Vec::new();
    let mut closing = Vec::new();
    for (index, choice) in choices.iter().enumerate() {
        let button = choice_button(index, choice, field);
        if choice.answer.is_some() || !wrapped {
            answers.push(button);
        } else {
            closing.push(button);
        }
    }
    (answers, closing)
}

/// One button of the dialog: it closes the dialog, then hands over the text of the field.
fn choice_button(index: usize, choice: &Choice, field: &Option<Entity<InputState>>) -> gpui_kit::AnyElement {
    let answer = choice.answer.clone();
    let field = field.clone();
    let button = Button::new(("dialog-choice", index)).label(choice.label.clone());
    let button = if choice.danger { button.danger() } else { button.primary() };
    button
        .on_click(move |_, window: &mut Window, cx: &mut App| {
            let text = field.as_ref().map(|field| field.read(cx).value().to_string());
            window.close_dialog(cx);
            if let Some(answer) = &answer {
                answer(text.as_deref(), window, cx);
            }
        })
        .into_any_element()
}

/// A text field for a dialog, built before the dialog opens so it keeps what was typed.
pub fn field(window: &mut Window, cx: &mut App, text: &str) -> Entity<InputState> {
    cx.new(|cx| InputState::new(window, cx).default_value(text))
}
