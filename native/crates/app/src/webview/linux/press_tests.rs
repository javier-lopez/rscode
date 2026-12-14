//! A press into a webview and GPUI's focus (`blur_on_press`).

use super::blur_on_press;

/// A press into a view leaves no GPUI element focused: with the editor's focus kept, the workbench's next render
/// gave the keyboard back to GPUI (`update_webview_panels`), and the view had it again only from the host page's
/// polled `did-focus` (the Claude Code chat's caret showed after 155 ms median, after none at all on 5 clicks of
/// 20, and keys typed right after the click reached the editor).
#[gpui::test]
fn a_press_into_a_view_takes_the_keyboard_from_the_focused_element(cx: &mut gpui::TestAppContext) {
    struct Editor(gpui::FocusHandle);
    impl gpui::Render for Editor {
        fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
            use gpui::InteractiveElement;
            gpui::div().track_focus(&self.0)
        }
    }
    let (editor, cx) = cx.add_window_view(|_, cx| Editor(cx.focus_handle()));
    cx.update(|window, cx| {
        let focus = editor.read(cx).0.clone();
        window.focus(&focus, cx);
    });
    assert!(cx.update(|window, cx| window.focused(cx)).is_some(), "the editor has the focus");
    cx.update(|window, cx| blur_on_press(window, cx));
    cx.run_until_parked();
    assert!(cx.update(|window, cx| window.focused(cx)).is_none(), "no GPUI element keeps the focus");
}
