use std::collections::BTreeSet;

use open_shen_types::{ItemCount, ItemType, SceneId, SceneType};
use serde::Deserialize;

use crate::{Area, PackDir, PackError, ResourcePack, read_json};

const PATH: &str = "Server/VeteranStart.json";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VeteranStart {
    pub open_states: BTreeSet<u32>,
    pub world_scenes: BTreeSet<SceneId>,
    #[serde(default)]
    pub tools: Vec<ItemCount>,
    pub home_module: Option<u32>,
    #[serde(default)]
    pub open_commission_cities: bool,
}

impl VeteranStart {
    pub(crate) fn load(
        pack: &PackDir,
        data: &ResourcePack,
        areas: &[Area],
    ) -> Result<Option<Self>, PackError> {
        let required = [Area::Avatar, Area::Item, Area::Scene];
        if !required.iter().all(|area| areas.contains(area)) || !pack.exists(PATH) {
            return Ok(None);
        }

        let start: Self = read_json(pack, PATH)?;
        for &id in &start.open_states {
            if !data.avatar().open_states.contains(id) {
                return Err(invalid(format!("unknown open state {id}")));
            }
        }

        for &id in &start.world_scenes {
            let scene = data.scene().scenes.get(id);
            if !scene.is_some_and(|row| row.scene_type == SceneType::World) {
                return Err(invalid(format!("not a world scene: {id}")));
            }
        }

        if let Some(id) = start.home_module
            && areas.contains(&Area::Home)
            && !data.home().modules.get(id).is_some_and(|row| row.is_free)
        {
            return Err(invalid(format!("not a free home module: {id}")));
        }

        start.validate_tools(data)?;
        Ok(Some(start))
    }

    fn validate_tools(&self, data: &ResourcePack) -> Result<(), PackError> {
        let mut ids = BTreeSet::new();
        for &ItemCount { item, count } in &self.tools {
            let row = data.item().materials.get(item);
            let valid = row.is_some_and(|row| {
                row.item_type == ItemType::Material
                    && !row.use_on_gain
                    && (1..=row.stack_limit).contains(&count)
            });
            if !valid || !ids.insert(item) {
                return Err(invalid(format!(
                    "invalid or duplicate tool {item} × {count}"
                )));
            }
        }

        Ok(())
    }
}

fn invalid(message: String) -> PackError {
    PackError::Invalid { path: PATH.to_owned(), row: 0, message }
}
