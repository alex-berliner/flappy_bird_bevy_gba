//! An example game written in the Bevy game engine and using the [`agb`] crate to allow running it
//! on the GameBoy Advance.

//! We declare our crate as `no_std`, as the GameBoy Advance doesn't have a port of the standard
//! library.
#![no_std]

//! We also declare the crate as not having a typical `main` function.
//! The `agb-gbafix` tool we use to generate our final ROM file expects an exported
//! function named `main` accepting no arguments and _never_ returning.
//! This is handled by [`main`].
#![no_main]

//! [`agb`] provides a global allocator, allowing us to use items from the [`alloc`] crate.
extern crate alloc;

use agb::{
    display::{object::SpriteLoader, palette16::Palette16},
    sound::dmg::EnvelopeSettings,
};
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
use log::info;
#[derive(Component)]
#[require(Gravity, Jumps, Velocity, Transform)]
struct Player;

#[derive(Component, Default)]
#[require(Velocity)]
struct Gravity;

#[derive(Component, Default)]
#[require(Transform)]
struct Velocity {
    x: f32,
    y: f32,
}

#[derive(Component, Default)]
struct Jumps {
    current: u8,
    max: u8,
}

struct Sprites {
    player: Sprite,
}

#[derive(Component)]
struct Bird {
    pub velocity: f32,
}

/// Main entry point.
#[expect(unsafe_code)]
#[unsafe(export_name = "main")]
pub extern "C" fn main() -> ! {
    let mut app = App::new();
    app.add_plugins(AgbPlugin.set(AgbSoundPlugin {
        enable_dmg: true,
        ..default()
    }));
    app.add_systems(Update, log_player_position);
    // `DefaultPlugins` includes `InputPlugin` which is problematic on the GameBoy Advance. See below.
    app.add_plugins((
        PanicHandlerPlugin,
        TaskPoolPlugin::default(),
        FrameCountPlugin,
        // currently needed for logging, why?
        TimePlugin,
        TransformPlugin,
        DiagnosticsPlugin,
        StatesPlugin,
    ));
    app.add_systems(
        PreUpdate,
        (
            gamepad_connection_system,
            gamepad_event_processing_system.after(gamepad_connection_system),
        )
        .in_set(InputSystem),
    );

    app.init_non_send_resource::<Option<Sprites>>();
    app.add_systems(Startup, (setup_video, load_sprites).chain());
    app.add_systems(Startup, spawn_player.after(load_sprites));

    app.add_systems(Startup, setup_level);
    app.add_systems(FixedUpdate, (
            control_player,
            // flip_player_sprite,
            apply_gravity,
            apply_friction,
            apply_velocity,
            clamp_player_to_screen,
            // reset_jumps,
    ));

    app.run();

    loop {}
}

fn spawn_player(mut commands: Commands, sprites: NonSend<Option<Sprites>>) {
    let sprites = sprites.as_ref().unwrap();
    commands.spawn((
        Transform::from_xyz(100.,0.,0.),
        sprites.player.clone(),
        Player,
        Jumps {
            max: 2,
            ..default()
        },
    ));
}

fn load_sprites(
    mut loader: NonSendMut<SpriteLoader>,
    mut handles: NonSendMut<SpriteHandles>,
    mut sprites: NonSendMut<Option<Sprites>>,
) {
    info!("sprite loadin");
    static GRAPHICS: &agb::display::object::Graphics =
        agb::include_aseprite!("./assets/hero.aseprite");

    static HERO: &agb::display::object::Tag = GRAPHICS.tags().get("Hero");

    let vram = loader.get_vram_sprite(HERO.sprite(0));

    let handle = handles.add(vram);

    let player = Sprite::new(handle);

    *sprites = Some(Sprites { player });
}

fn setup_video(mut video: ResMut<Video>) {
    // doesn't this need to be stored somewhere in bevy's db?
    // or is it ok to make one-time handles to this
    // might be better to store https://gemini.google.com/share/f34fc254792e
    let (_background, mut vram) = video.tiled0();

    vram.set_background_palettes(&[Palette16::new([0xA5A5; 16])]);
}

fn setup_level(
    mut commands: Commands,
    // asset_server: Res<AssetServer>,
    // window_query: Query<&mut Window, With<PrimaryWindow>>,
) {
    // commands.spawn(Camera2d::default());
    // commands.insert_resource(ClearColor(Color::srgb(0.5, 0.7, 0.8)));
}

fn log_player_position(
    time: Res<Time>,
) {
    // info!("bleep bloop");
    // info!("{:?}", time.delta_secs());
}

fn control_player(
    player: Single<(&mut Transform, &mut Jumps), With<Player>>,
    time: Res<Time>,
    gamepad: Single<&Gamepad>,
    // noise: ResMut<Noise>,
) {
    // player.
    let (mut transform, mut jumps) = player.into_inner();
    if gamepad.pressed(GamepadButton::DPadLeft) {
        transform.translation.x -= 1.;
        // velocity.x -= 1.;
        // info!("left!");
        info!("{:?} {:?}", time.delta_secs(), time.elapsed());
    }
    if gamepad.pressed(GamepadButton::DPadRight) {
        transform.translation.x += 1.;
        // velocity.x -= 1.;
        // info!("left!");
        info!("{:?} {:?}", time.delta_secs(), time.elapsed());
    }
}

fn apply_gravity(mut entities: Query<&mut Velocity, With<Gravity>>) {
    for mut velocity in &mut entities {
        velocity.y = (velocity.y + 0.4).clamp(-20., 20.);
    }
}

fn apply_friction(mut entities: Query<&mut Velocity>) {
    for mut velocity in &mut entities {
        velocity.x = velocity.x / 2.
    }
}

fn apply_velocity(mut entities: Query<(&mut Transform, &Velocity)>) {
    for (mut transform, velocity) in &mut entities {
        transform.translation.x += velocity.x;
        transform.translation.y += velocity.y;
    }
}

fn clamp_player_to_screen(mut player: Single<&mut Transform, With<Player>>) {
    player.translation.x = player.translation.x.clamp(0., 208.);
    player.translation.y = player.translation.y.clamp(0., 128.);
}
