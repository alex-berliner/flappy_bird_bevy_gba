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

//BIRD
const ASSET_SCALE: f32 = 4.0;
const FLAP_FORCE: f32 = 500./10.;
const GRAVITY: f32 = 2000./10.;
const VELOCITY_TO_ROTATION_RATIO: f32 = 7.5;
//OBSTACLE
const OBSTACLE_AMOUNT: i32 = 5;
const OBSTACLE_WIDTH: f32 = 32.;
const OBSTACLE_HEIGHT: f32 = 144.;
const OBSTACLE_VERTICAL_OFFSET: f32 = 30.;
const OBSTACLE_GAP_SIZE: f32 = 40.;
const OBSTACLE_SPACING: f32 = 60.;
const OBSTACLE_SCROLL_SPEED: f32 = 150.;
const OBSTACLE_MIDPOINT : f32 =  (OBSTACLE_HEIGHT / 2. + OBSTACLE_GAP_SIZE) * ASSET_SCALE;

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

// #[derive(Component)]
// struct Bird {
//     pub velocity: f32,
// }
#[derive(Component)]
struct Obstacle {
    pipe_direction: f32,
}

// // one time load information handle
// #[derive(Resource)]
// pub struct GameManager {
//     pub pipe_image: Handle<Image>,
//     pub window_dimensions: Vec2,
// }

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
            // apply_gravity,
            // apply_friction,
            // apply_velocity,
            // clamp_player_to_screen,
            // reset_jumps,
    ));

    app.run();

    loop {}
}

fn spawn_player(mut commands: Commands, sprites: NonSend<Option<Sprites>>) {
    let sprites = sprites.as_ref().unwrap();
    commands.spawn((
        Bird { velocity: 0. },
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
    player: Single<(&mut Transform, &mut Bird), With<Player>>,
    time: Res<Time>,
    gamepad: Single<&Gamepad>,
    // noise: ResMut<Noise>,
) {
    // player.
    let (mut transform, mut bird) = player.into_inner();
    // coordinates start from 0,0 in the top left
    if gamepad.pressed(GamepadButton::DPadUp) {
        // this will push the bird "downwards" since going positive the Y
        // brings the object lower. this is incorrect
        // however after subtracting the velocity from the translation, this
        // makes sense to be positive
        bird.velocity = FLAP_FORCE;
    }
    // gravity is (currently) positive, which means that it will add to the Y
    // position every frame, which moves the object down. this is correct
    bird.velocity -= time.delta_secs() * GRAVITY;
    // it doesn't seems intuitive that we should be subtracting the velocity
    // from the translation. i think the other variables should be devised so
    // that this adds. so now when the velocity is negative, the bird will move
    // up. i actually don't like this. it may be better to subtract since it's
    // less intutive to maintain negative units all over the place
    transform.translation.y -= bird.velocity * time.delta_secs();
    info!("V: {:>5.2} T: {:>5.2}", bird.velocity, transform.translation.y);
    // transform.rotation = Quat::from_axis_angle(
    //     Vec3::Z,
    //     f32::clamp(bird.velocity / VELOCITY_TO_ROTATION_RATIO, -90., 90.).to_radians(),
    // );
    // if gamepad.pressed(GamepadButton::DPadRight) {
    //     transform.translation.x += 1.;
    //     // velocity.x -= 1.;
    //     // info!("left!");
    //     info!("{:?} {:?}", time.delta_secs(), time.elapsed());
    // }
}
