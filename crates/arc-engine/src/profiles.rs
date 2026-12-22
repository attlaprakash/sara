use std::collections::HashMap;
use std::path::PathBuf;

use arc_core::{Profile, ProfileId};
use wry::WebContext;

/// Manages isolated `wry::WebContext` storage directories per Arc Profile.
pub struct ProfileContextStore {
    root_dir: PathBuf,
    contexts: HashMap<ProfileId, WebContext>,
}

impl ProfileContextStore {
    pub fn new(root_dir: PathBuf) -> Self {
        Self {
            root_dir,
            contexts: HashMap::new(),
        }
    }

    pub fn get_or_create(&mut self, profile: &Profile) -> &mut WebContext {
        self.contexts.entry(profile.id).or_insert_with(|| {
            if profile.is_incognito {
                WebContext::new(None)
            } else {
                let dir = self.root_dir.join("profiles").join(&profile.data_dir_name);
                let _ = std::fs::create_dir_all(&dir);
                WebContext::new(Some(dir))
            }
        })
    }
}
