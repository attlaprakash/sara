use std::collections::HashSet;
use std::sync::Arc;

use arc_adblock::ArcAdblocker;
use arc_core::TabId;
use parking_lot::RwLock;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_KEY_EVENT_KIND, COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN,
    COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN, COREWEBVIEW2_WEB_RESOURCE_CONTEXT,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST,
};
use webview2_com::{AcceleratorKeyPressedEventHandler, WebResourceRequestedEventHandler, take_pwstr};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows::core::{HSTRING, PWSTR};
use wry::WebViewExtWindows;

use crate::LiveTabContext;

fn map_resource_context(ctx: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> &'static str {
    if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT {
        "document"
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET {
        "stylesheet"
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE {
        "image"
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA {
        "media"
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT {
        "font"
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT {
        "script"
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST {
        "xmlhttprequest"
    } else {
        "other"
    }
}

/// Attaches uBlock-style network request blocking to WebView2's `ICoreWebView2`.
pub fn attach_webview2_adblocker(
    webview: &wry::WebView,
    adblocker: ArcAdblocker,
    tab_ctx: LiveTabContext,
    on_blocked: Arc<dyn Fn(TabId) + Send + Sync>,
) -> anyhow::Result<()> {
    let core_wv = webview.webview();
    let env = webview.environment();

    unsafe {
        core_wv.AddWebResourceRequestedFilter(
            &HSTRING::from("*"),
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
        )?;

        let mut token: i64 = 0;
        core_wv.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |_sender, args| {
                let Some(args) = args else {
                    return Ok(());
                };
                let Ok(req) = args.Request() else {
                    return Ok(());
                };

                let mut uri_raw = PWSTR::null();
                if req.Uri(&mut uri_raw).is_err() || uri_raw.is_null() {
                    return Ok(());
                }
                let req_url = take_pwstr(uri_raw);

                let mut ctx = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
                let _ = args.ResourceContext(&mut ctx);
                let res_type = map_resource_context(ctx);

                let source_url = tab_ctx.current_url.read().clone();
                let decision =
                    adblocker.check_request(&req_url, &source_url, res_type, Some(tab_ctx.tab_id));

                if decision.blocked {
                    let mime = decision.redirect_mime.unwrap_or("text/plain");
                    let headers = HSTRING::from(format!(
                        "Content-Type: {mime}\r\nAccess-Control-Allow-Origin: *\r\n"
                    ));
                    if let Ok(response) = env.CreateWebResourceResponse(
                        None,
                        200,
                        &HSTRING::from("OK"),
                        &headers,
                    ) {
                        let _ = args.SetResponse(Some(&response));
                        on_blocked(tab_ctx.tab_id);
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
    }

    Ok(())
}

fn vk_to_key_name(vk: u32) -> Option<String> {
    let s = match vk {
        0x41..=0x5A => return Some(((vk as u8).to_ascii_lowercase() as char).to_string()),
        0x30..=0x39 => return Some(((vk as u8) as char).to_string()),
        0x70..=0x7B => return Some(format!("f{}", vk - 0x6F)),
        0x08 => "backspace",
        0x09 => "tab",
        0x0D => "enter",
        0x1B => "escape",
        0x20 => "space",
        0x25 => "left",
        0x26 => "up",
        0x27 => "right",
        0x28 => "down",
        0xBB => "=",
        0xBC => ",",
        0xBD => "-",
        0xBE => ".",
        0xBF => "/",
        0xDB => "[",
        0xDD => "]",
        _ => return None,
    };
    Some(s.to_string())
}

fn is_builtin_browser_chord(chord: &str) -> bool {
    matches!(
        chord,
        "f5" | "alt+left" | "alt+right" | "ctrl+tab" | "ctrl+shift+tab"
    )
}

/// Hooks `ICoreWebView2Controller::add_AcceleratorKeyPressed` so browser shortcuts
/// bypass webpage focus and trigger Sara directly.
pub fn attach_webview2_shortcuts(
    webview: &wry::WebView,
    registered_chords: Arc<RwLock<HashSet<String>>>,
    on_shortcut: Arc<dyn Fn(String) + Send + Sync>,
) -> anyhow::Result<()> {
    let controller = webview.controller();
    unsafe {
        let mut token: i64 = 0;
        controller.add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_sender, args| {
                let Some(args) = args else {
                    return Ok(());
                };
                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
                if args.KeyEventKind(&mut kind).is_err() {
                    return Ok(());
                }
                if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                    && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
                {
                    return Ok(());
                }
                let mut vk: u32 = 0;
                if args.VirtualKey(&mut vk).is_err() {
                    return Ok(());
                }
                let Some(key_name) = vk_to_key_name(vk) else {
                    return Ok(());
                };

                let ctrl = (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
                let alt = (GetKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0;
                let shift = (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;

                let mut parts: Vec<&str> = Vec::with_capacity(4);
                if ctrl {
                    parts.push("ctrl");
                }
                if alt {
                    parts.push("alt");
                }
                if shift {
                    parts.push("shift");
                }
                parts.push(&key_name);
                let chord = parts.join("+");

                let matched =
                    is_builtin_browser_chord(&chord) || registered_chords.read().contains(&chord);
                if matched {
                    let _ = args.SetHandled(true);
                    on_shortcut(chord);
                }
                Ok(())
            })),
            &mut token,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_virtual_keys_to_normalized_chord_names() {
        assert_eq!(vk_to_key_name(0x54).as_deref(), Some("t"));
        assert_eq!(vk_to_key_name(0x57).as_deref(), Some("w"));
        assert_eq!(vk_to_key_name(0x74).as_deref(), Some("f5"));
        assert_eq!(vk_to_key_name(0x7A).as_deref(), Some("f11"));
        assert_eq!(vk_to_key_name(0x7B).as_deref(), Some("f12"));
        assert_eq!(vk_to_key_name(0xBC).as_deref(), Some(","));
        assert_eq!(vk_to_key_name(0x25).as_deref(), Some("left"));
        assert_eq!(vk_to_key_name(0x27).as_deref(), Some("right"));
        assert_eq!(vk_to_key_name(0x09).as_deref(), Some("tab"));
    }

    #[test]
    fn recognizes_builtin_navigation_chords() {
        assert!(is_builtin_browser_chord("f5"));
        assert!(is_builtin_browser_chord("alt+left"));
        assert!(is_builtin_browser_chord("alt+right"));
        assert!(is_builtin_browser_chord("ctrl+tab"));
        assert!(is_builtin_browser_chord("ctrl+shift+tab"));
        assert!(!is_builtin_browser_chord("ctrl+c"));
        assert!(!is_builtin_browser_chord("ctrl+v"));
    }
}
