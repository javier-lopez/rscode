//! The order of a view's input across WebKit's two queues (`PressOrder`): the keys typed right after a press wait for
//! the page to report that press (`PRESS_SCRIPT`).

use std::collections::VecDeque;
use std::time::Duration;

/// The script message handler a view's page reports its presses to (`PRESS_SCRIPT`), and the isolated world both live
/// in: the page's own scripts cannot reach or replace them.
pub(super) const PRESS_HANDLER: &str = "rscodePress";
pub(super) const PRESS_WORLD: &str = "rscode-press";

/// Reports each `mousedown` of a view's page, injected into every frame (the content frame's own frames too: Simple
/// Browser shows its page in a frame of another origin) in an isolated world of each. A content frame's document is
/// written after its frame loads (index.html `onFrameLoaded`), and `document.open` drops every listener of its window
/// (Document.cpp `removeAllEventListeners`) while no script is injected again, so a frame's listener also goes on each
/// of its frames' windows once that frame's load event reaches its element. One listener function per window
/// (`rscodePressReport`, seen only in this world, kept across `document.open` as the window is) makes the frame's own
/// listener and its parent's one listener, so a press reports once.
pub(super) const PRESS_SCRIPT: &str = r#"(() => {
  const handler = window.webkit.messageHandlers.rscodePress;
  const watch = target => target.addEventListener('mousedown', target.rscodePressReport ??= () => handler.postMessage(0), true);
  watch(window);
  document.addEventListener('load', event => {
    const frame = event.target;
    if (frame instanceof HTMLIFrameElement && frame.contentDocument) {
      watch(frame.contentWindow);
    }
  }, true);
})();"#;

/// How long the keys typed after a press wait for its page's report (`PRESS_SCRIPT`) at most: a press that gives the
/// page no `mousedown` reports nothing, and its keys go after this wait. Measured on the harness's private display (2026-12-14, 411
/// presses: `clicktype` alone and with up to four instances at once, and the full harness): every press was reported,
/// press -> report median 6.5 ms, p99 583 ms, at most 754 ms with four instances starving each other (the report
/// waits for `pump_gtk`, which waits for GPUI's frame). Twice that, so no reported press is cut short.
pub(super) const PRESS_REPORT_TIMEOUT: Duration = Duration::from_millis(1500);

/// The order of a view's input across WebKit's two queues. WebKit sends a mouse event to the web process only once
/// the previous one is done (WebPageProxy.cpp `handleMouseEvent`, `mouseEventHandlingCompleted`), and the web process
/// answers a hovering mouse move only after its next rendering update (WebPage.cpp `m_deferredDidReceiveMouseEvent`),
/// which reaches WebKit here only when `pump_gtk` runs; a key goes out at once whenever no key is pending
/// (`handleKeyboardEvent`). So a key typed right after a press reached the page before the press: the textarea the
/// press focuses never saw it. Chromium, upstream, keeps input in one ordered stream. Here the keys typed after a
/// press wait until the page reports the press's `mousedown`, or `PRESS_REPORT_TIMEOUT` passed; keys with no press
/// pending go at once.
pub(super) struct PressOrder<T> {
    /// The press whose report the held keys wait for, by number.
    pending: Option<u64>,
    presses: u64,
    held: VecDeque<T>,
}

impl<T> Default for PressOrder<T> {
    fn default() -> Self {
        PressOrder { pending: None, presses: 0, held: VecDeque::new() }
    }
}

impl<T> PressOrder<T> {
    /// A press went to WebKit: the keys after it wait. Its number, for `timed_out`.
    pub(super) fn press(&mut self) -> u64 {
        self.presses += 1;
        self.pending = Some(self.presses);
        self.presses
    }

    /// `key`, back when it goes to the page now; held behind a press not yet reported.
    pub(super) fn key(&mut self, key: T) -> Option<T> {
        if self.pending.is_none() {
            return Some(key);
        }
        self.held.push_back(key);
        None
    }

    /// The page reported a press (or the view gives the keyboard up): every held key goes, in order.
    pub(super) fn release(&mut self) -> Vec<T> {
        self.pending = None;
        self.held.drain(..).collect()
    }

    /// Press `press` went unreported for `PRESS_REPORT_TIMEOUT`: its held keys go, unless a later press holds them.
    pub(super) fn timed_out(&mut self, press: u64) -> Vec<T> {
        match self.pending == Some(press) {
            true => self.release(),
            false => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PressOrder;

    /// Keys typed right after a press wait for the page's report of it, in order: sent at once, a key could reach the
    /// page before the press that focuses its textarea (WebKit's key queue does not wait for its mouse queue), and the
    /// first key of a word typed right after a click into the Claude Code chat was lost. Keys with no press pending go
    /// at once, and a late timeout of an earlier press releases nothing of a later one.
    #[test]
    fn keys_after_a_press_wait_for_its_report_in_order() {
        let mut order = PressOrder::default();
        assert_eq!(order.key('a'), Some('a'), "no press pending: the key goes now");
        let first = order.press();
        assert_eq!((order.key('q'), order.key('z')), (None, None), "behind the press");
        assert_eq!(order.release(), ['q', 'z'], "the report releases them in order");
        assert_eq!(order.key('j'), Some('j'), "reported: keys go now again");

        let second = order.press();
        assert_eq!(order.key('x'), None);
        assert_eq!(order.timed_out(first), Vec::<char>::new(), "the earlier press's timeout holds the later one's keys");
        assert_eq!(order.timed_out(second), ['x'], "an unreported press lets its keys go");
        assert_eq!(order.key('y'), Some('y'));
        assert_eq!(order.release(), Vec::<char>::new());
    }
}
