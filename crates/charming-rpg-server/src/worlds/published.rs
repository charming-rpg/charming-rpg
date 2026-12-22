//! Designs published as scenarios, which New world offers (see Published scenarios in docs/server/api-server.md). What is published is kept in the users' store, and
//! written out as a folder by the scenario's id, beside the world files, so
//! a world made from it, its next chapter, its House rules and the
//! characters made for its seats load it as they load the server's own, by
//! its id. A folder missing, e.g. after a restore, is written again from
//! the store.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use charming_rpg_storage::Published;

use super::content::ScenarioInfo;
use super::{WorldError, Worlds, check_name};
use crate::signin::User;

/// The file in a kept scenario's folder naming the design it was kept from.
const FROM: &str = ".design";

/// The file in a kept scenario's folder saying what New world lists of it,
/// so it is not loaded again for each list.
const INFO: &str = ".scenario.json";

/// One scenario kept at a time, so two requests never write one folder.
static KEEPING: Mutex<()> = Mutex::new(());

impl Worlds {
    /// Where published scenarios are kept, each a folder by its id.
    fn kept_scenarios(&self) -> PathBuf {
        self.config.worlds.join("scenarios")
    }

    /// The folder of a published scenario, kept, or written again from the
    /// users' store if it is missing. A folder is kept when its design is
    /// unpublished, as worlds made from it still load it by its id.
    pub(super) fn kept_scenario(&self, id: &str) -> Option<PathBuf> {
        check_name("scenario", id).ok()?;
        let dir = self.kept_scenarios().join(id);
        if dir.join(FROM).is_file() {
            return Some(dir);
        }
        let published = self.sign_in()?.users().published_as(id).ok().flatten()?;
        let info = self.published_info(&published).ok()?;
        self.keep_published(&published, &info).ok()
    }

    /// The design a kept scenario's folder was kept from, if there is one:
    /// a design removed or unpublished keeps it, for its worlds.
    pub fn kept_scenario_from(&self, id: &str) -> Option<String> {
        check_name("scenario", id).ok()?;
        let from = std::fs::read_to_string(self.kept_scenarios().join(id).join(FROM)).ok()?;
        Some(from.trim().to_string())
    }

    /// Whether the server's content directory has a scenario of this id.
    pub fn has_own_scenario(&self, id: &str) -> bool {
        self.config.content.join("scenarios").join(id).is_dir()
    }

    /// Whether `user` may make a world, or a next chapter, from scenario
    /// `id`: one of the server's, or one they have published. A design
    /// published by someone else is offered to its owner alone, for now
    /// (see Sharing a design with other GMs in BACKLOG.md).
    pub fn may_use_scenario(&self, user: Option<&User>, id: &str) -> Result<(), WorldError> {
        check_name("scenario", id)?;
        if self.config.content.join("scenarios").join(id).is_dir() {
            return Ok(());
        }
        let no_scenario = || WorldError::NoContent {
            what: "scenario",
            name: id.into(),
        };
        let Some(sign_in) = self.sign_in() else {
            return Err(no_scenario());
        };
        match (sign_in.users().published_as(id)?, user) {
            (Some(published), Some(user)) if published.owner == user.id => Ok(()),
            _ => Err(no_scenario()),
        }
    }

    /// What New world lists of the scenarios `user` has published, beside
    /// the server's.
    pub fn own_scenarios(&self, user: &User) -> Result<Vec<ScenarioInfo>, WorldError> {
        let Some(sign_in) = self.sign_in() else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for published in sign_in.users().published(&user.id)? {
            let kept = self.kept_scenarios().join(&published.scenario).join(INFO);
            let info = match std::fs::read_to_string(&kept)
                .ok()
                .and_then(|text| serde_json::from_str::<ScenarioInfo>(&text).ok())
            {
                Some(info) => info,
                None => {
                    let info = self.published_info(&published)?;
                    self.keep_published(&published, &info)?;
                    info
                }
            };
            out.push(info);
        }
        Ok(out)
    }

    /// What New world lists of a published design, as it was published.
    pub(crate) fn published_info(&self, published: &Published) -> Result<ScenarioInfo, WorldError> {
        let defs = self
            .design_game(&published.system, &published.files)?
            .map_err(|report| {
                WorldError::Content(format!(
                    "{} was published with errors:\n{report}",
                    published.name
                ))
            })?;
        let mut info = ScenarioInfo::of(
            published.scenario.clone(),
            &published.system,
            &defs.scenario,
        );
        info.design = Some(published.design.clone());
        Ok(info)
    }

    /// Keeps what a design published as a folder by its scenario's id, with
    /// what New world lists of it, in place of what was kept before.
    pub(crate) fn keep_published(
        &self,
        published: &Published,
        info: &ScenarioInfo,
    ) -> Result<PathBuf, WorldError> {
        let id = &published.scenario;
        check_name("scenario", id)?;
        let _one = KEEPING.lock().unwrap_or_else(PoisonError::into_inner);
        let root = self.kept_scenarios();
        let dir = root.join(id);
        if let Ok(from) = std::fs::read_to_string(dir.join(FROM))
            && from.trim() != published.design
        {
            return Err(WorldError::Content(format!(
                "another GM's scenario was kept with the id `{id}`: give {} another id in its `scenario` block",
                published.name
            )));
        }
        let listed = serde_json::to_string(info)
            .map_err(|e| WorldError::Storage(format!("cannot keep scenario `{id}`: {e}")))?;
        let kept = [(INFO, listed.as_str()), (FROM, published.design.as_str())];
        super::gm_layers::replace_folder(&root, id, &published.files, &kept, "scenario")
    }
}
