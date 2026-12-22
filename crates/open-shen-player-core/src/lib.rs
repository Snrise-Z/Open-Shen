//! The player side's core: profile, properties, open states and the player's own clocks.

pub mod avatar;
pub mod basic;
pub mod commands;
pub mod dungeon_records;
pub mod equip;
pub mod event;
pub mod intent;
pub mod item;
pub mod proto;
pub mod scene_progress;
pub mod team;
mod veteran;

use open_shen_ecs::plugin::{PlayerPhase, Plugin, Registrar};

pub const PLUGIN: Plugin = Plugin { name: "player-core", api: 1, build };

fn build(registrar: &mut Registrar) {
    registrar.on_player(PlayerPhase::Login, veteran::on_login);
    basic::register(registrar);
    item::register(registrar);
    avatar::register(registrar);
    team::register(registrar);
    scene_progress::register(registrar);
    dungeon_records::register(registrar);
    commands::register(registrar);
}
