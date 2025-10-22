//! A bare-bones example showing minimal setup.

#![no_std]
#![no_main]

use bevy::prelude::*;
use bevy_mod_gba::prelude::*;
use log::info;
use bevy::{
    app::PanicHandlerPlugin,
    diagnostic::{DiagnosticsPlugin, FrameCountPlugin},
    input::{
        InputSystem,
        gamepad::{gamepad_connection_system, gamepad_event_processing_system},
    },
    prelude::*,
    state::app::StatesPlugin,
    time::TimePlugin,
};

use bevy_mod_gba::{AgbSoundPlugin, Sprite, SpriteHandles, Video, prelude::*};

/// Main entry point.
#[expect(unsafe_code)]
#[unsafe(export_name = "main")]
pub extern "C" fn main() -> ! {
    let mut app = App::new();
    app.add_plugins(AgbPlugin/* .set(AgbSoundPlugin {
        enable_dmg: true,
        ..default()
    }) */);
    app.add_systems(Update, log_player_position);
    // `DefaultPlugins` includes `InputPlugin` which is problematic on the GameBoy Advance. See below.
    app.add_plugins((
        // PanicHandlerPlugin,
        // TaskPoolPlugin::default(),
        // FrameCountPlugin,
        // currently needed for logging, why?
        TimePlugin,
        // TransformPlugin,
        // DiagnosticsPlugin,
        // StatesPlugin,
    ));
    app.add_systems(
        PreUpdate,
        (
            gamepad_connection_system,
            gamepad_event_processing_system.after(gamepad_connection_system),
        )
        .in_set(InputSystem),
    );

    app.add_systems(FixedUpdate, control_player);
    app.run();

    loop {}
}

fn log_player_position(
    time: Res<Time>,
) {
    // info!("bleep bloop");
    // info!("{:?}", time.delta_secs());
}


fn control_player(
    // player: Single<(&mut Velocity, &mut Jumps), With<Player>>,
    time: Res<Time>,
    gamepad: Single<&Gamepad>,
    // noise: ResMut<Noise>,
) {
    if gamepad.pressed(GamepadButton::DPadLeft) {
        // info!("left!");
        info!("{:?} {:?}", time.delta_secs(), time.elapsed());
    }
}