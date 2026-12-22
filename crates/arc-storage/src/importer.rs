use std::collections::HashMap;

use anyhow::Context;
use arc_core::{Profile, ProfileId, Space, SpaceId, SpaceTheme, Tab, TabKind};
use serde_json::Value;

#[derive(Debug, Default)]
pub struct ArcImportResult {
    pub spaces: Vec<Space>,
    pub tabs: Vec<Tab>,
    pub imported_count: usize,
}

/// Imports spaces, pinned tabs, favorites, and today tabs from Arc's `StorableSidebar.json`.
/// Helpful ahead of Arc's December 22, 2026 sunset so users keep their sidebar intact.
pub fn import_storable_sidebar(json_str: &str, profile: &Profile) -> anyhow::Result<ArcImportResult> {
    let root: Value = serde_json::from_str(json_str).context("invalid Arc StorableSidebar.json")?;
    let Some(containers) = root
        .pointer("/sidebar/containers")
        .and_then(Value::as_array)
    else {
        return Ok(ArcImportResult::default());
    };

    let mut result = ArcImportResult::default();
    let mut item_map: HashMap<String, &Value> = HashMap::new();

    for container in containers {
        if let Some(items) = container.get("items").and_then(Value::as_array) {
            let mut idx = 0;
            while idx + 1 < items.len() {
                if let (Some(id), Some(obj)) = (items[idx].as_str(), items.get(idx + 1)) {
                    if obj.is_object() {
                        item_map.insert(id.to_string(), obj);
                        idx += 2;
                        continue;
                    }
                }
                idx += 1;
            }
        }

        if let Some(spaces) = container.get("spaces").and_then(Value::as_array) {
            let mut idx = 0;
            while idx + 1 < spaces.len() {
                if let (Some(_sid), Some(space_obj)) = (spaces[idx].as_str(), spaces.get(idx + 1)) {
                    if space_obj.is_object() {
                        let space_name = space_obj
                            .get("title")
                            .and_then(Value::as_str)
                            .unwrap_or("Imported Space")
                            .to_string();
                        let space_id = SpaceId::new();
                        result.spaces.push(Space {
                            id: space_id,
                            profile_id: profile.id,
                            name: space_name,
                            icon: "folder".into(),
                            theme: default_imported_theme(result.spaces.len()),
                            appearance: arc_core::SpaceAppearance::FollowBrowser,
                            auto_archive_secs: 12 * 3600,
                        });

                        if let Some(cids) = space_obj.get("containerIDs").and_then(Value::as_array) {
                            let mut cid_idx = 0;
                            while cid_idx + 1 < cids.len() {
                                let kind_label = cids[cid_idx].as_str().unwrap_or("");
                                let tab_kind = if kind_label.eq_ignore_ascii_case("pinned") {
                                    TabKind::Pinned
                                } else {
                                    TabKind::Today
                                };
                                let container_id = cids[cid_idx + 1].as_str().unwrap_or("");
                                if let Some(container_item) = item_map.get(container_id) {
                                    collect_tabs_recursive(
                                        container_item,
                                        &item_map,
                                        profile.id,
                                        space_id,
                                        tab_kind,
                                        &mut result,
                                    );
                                }
                                cid_idx += 2;
                            }
                        }
                        idx += 2;
                        continue;
                    }
                }
                idx += 1;
            }
        }
    }

    Ok(result)
}

fn collect_tabs_recursive(
    node: &Value,
    item_map: &HashMap<String, &Value>,
    profile_id: ProfileId,
    space_id: SpaceId,
    tab_kind: TabKind,
    result: &mut ArcImportResult,
) {
    if let Some(tab_data) = node.pointer("/data/tab") {
        if let Some(url) = tab_data.get("savedURL").and_then(Value::as_str) {
            let title = tab_data
                .get("savedTitle")
                .and_then(Value::as_str)
                .or_else(|| node.get("title").and_then(Value::as_str))
                .unwrap_or(url);
            result.tabs.push(Tab::new(
                profile_id,
                Some(space_id),
                tab_kind,
                url,
                title,
            ));
            result.imported_count += 1;
        }
    }

    if let Some(children) = node.get("childrenIds").and_then(Value::as_array) {
        for child_id in children {
            if let Some(id_str) = child_id.as_str() {
                if let Some(child_node) = item_map.get(id_str) {
                    collect_tabs_recursive(
                        child_node,
                        item_map,
                        profile_id,
                        space_id,
                        tab_kind,
                        result,
                    );
                }
            }
        }
    }
}

fn default_imported_theme(idx: usize) -> SpaceTheme {
    const PALETTES: &[(u32, u32, u32)] = &[
        (0x161826FF, 0x201B38FF, 0x8B7CFF),
        (0x131F1DFF, 0x1A2E2AFF, 0x4DD4A9),
        (0x241920FF, 0x331F29FF, 0xFF8A7A),
        (0x171E2BFF, 0x1D2C40FF, 0x62A8FF),
    ];
    let (bg, bg_alt, accent) = PALETTES[idx % PALETTES.len()];
    SpaceTheme {
        name: "Imported".into(),
        sidebar_bg: bg,
        sidebar_bg_alt: bg_alt,
        accent,
        surface: 0x262B3DFF,
        text_primary: 0xF3F4FAFF,
        text_muted: 0x99A0BFFF,
        border: 0x333854FF,
        is_dark: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_spaces_and_pinned_tabs_from_arc_sidebar_json() {
        let sample = r#"{
            "sidebar": {
                "containers": [
                    {
                        "items": [
                            "pin-container", { "id": "pin-container", "childrenIds": ["tab-1"] },
                            "tab-1", {
                                "id": "tab-1",
                                "title": "Rust",
                                "data": {
                                    "tab": {
                                        "savedURL": "https://www.rust-lang.org",
                                        "savedTitle": "Rust Language"
                                    }
                                }
                            }
                        ],
                        "spaces": [
                            "space-1", {
                                "title": "Dev",
                                "containerIDs": ["pinned", "pin-container"]
                            }
                        ]
                    }
                ]
            }
        }"#;
        let profile = Profile {
            id: ProfileId::new(),
            name: "Personal".into(),
            data_dir_name: "p".into(),
            is_incognito: false,
        };
        let imported = import_storable_sidebar(sample, &profile).unwrap();
        assert_eq!(imported.spaces.len(), 1);
        assert_eq!(imported.spaces[0].name, "Dev");
        assert_eq!(imported.imported_count, 1);
        assert_eq!(imported.tabs[0].pinned_url.as_deref(), Some("https://www.rust-lang.org"));
        assert!(imported.tabs[0].is_sleeping);
    }
}
