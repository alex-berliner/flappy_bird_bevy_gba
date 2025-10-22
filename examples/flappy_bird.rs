//! A bare-bones example showing minimal setup.

#![no_std]
#![no_main]

use bevy::prelude::*;
use bevy_mod_gba::prelude::*;
use log::info;

/// Main entry point.
#[expect(unsafe_code)]
#[unsafe(export_name = "main")]
pub extern "C" fn main() -> ! {
    let mut app = App::new();
    app.add_plugins(AgbPlugin);
    app.add_systems(Update, log_player_position);
    app.run();

    loop {}
}

// #[derive(Component)]
// #[require(Gravity, Jumps, Velocity, Transform)]
// struct Player;

fn log_player_position() {
    info!("bleep bloop");
}