/*
working:
- basic sprite loading
- basic gameplay loop
-- bird physics and responds to input
not working:
- pipe rendering
- pipe movement
- bird and pipe collision
- gamestate reset
- stretch: make it pc/gba cross compatible
work list:
- render a pipe
-- create a "pipe" object that handles its rendering
--- what bevy resources help me? i may benefit from inserting it directly as an ecs entity
---- as long as the pipe object has a translation it can update the position
----- pipes have multiple sprites so maybe make a sprite list component
------ entities should be inserted into the system with a sprite list. then a
        component should update the position of all the sprites
- pipe movement
-- math for where pipes should be
- bird and pipe collision
-- look for components With<Bird> and Without<Bird> to see if they overlap
--- make an EventWriter and Reader that handle `CollisionEvent`s
- gamestate reset
*/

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
enum GameObjectType {
    Bird,
    TopPipe,
    BotPipe,
}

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

struct PipeSprites {
    top_left: Sprite,
    top_right: Sprite,
    left: Sprite,
    right: Sprite,
    center: Sprite,
}

struct Sprites {
    player: Sprite,
    pipe_sprites: PipeSprites,
}

#[derive(Component)]
struct Obstacle {
    pipe_direction: f32,
}

// one time load information handle
#[derive(Resource)]
pub struct GameManager {
    // pub pipe_image: Handle<Image>,
    pub window_dimensions: Vec2,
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
    app.add_systems(Startup, spawn_pipe.after(load_sprites));

    app.add_systems(Startup, setup_level);
    app.add_systems(FixedUpdate, (
            update_bird.in_set(TransformSystem::TransformPropagate),
            position_update,
    ));

    app.run();

    loop {}
}

// ideally there should be some kind of update function that dynamically
// adds and removes children from these pipes based on their height
fn spawn_pipe(mut commands: Commands,
              sprites: NonSend<Option<Sprites>>) {
    let sprites = sprites.as_ref().unwrap();
    let pipe_parent = commands.spawn((
        Transform::from_xyz(0.,0.,0.),
        GameObjectType::BotPipe,
    )).id();
    let pipe_sprites = vec![
        commands.spawn((
            sprites.pipe_sprites.top_left.clone(),
            Transform::from_xyz(0.,0.,0.)
        )).id(),
        commands.spawn((
            sprites.pipe_sprites.center.clone(),
            Transform::from_xyz(8.,0.,0.)
        )).id(),
        commands.spawn((
            sprites.pipe_sprites.top_right.clone(),
            Transform::from_xyz(16.,0.,0.)
        )).id(),
        commands.spawn((
            sprites.pipe_sprites.left.clone(),
            Transform::from_xyz(0.,8.,0.)
        )).id(),
        commands.spawn((
            sprites.pipe_sprites.center.clone(),
            Transform::from_xyz(8.,8.,0.)
        )).id(),
        commands.spawn((
            sprites.pipe_sprites.right.clone(),
            Transform::from_xyz(16.,8.,0.)
        )).id(),
    ];
    commands.entity(pipe_parent).add_children(&pipe_sprites);
}

fn spawn_player(mut commands: Commands,
                sprites: NonSend<Option<Sprites>>) {
    let sprites = sprites.as_ref().unwrap();
    let bird1 = commands.spawn((
        Bird { velocity: 0. },
        Transform::from_xyz(100.,0.,0.),
        Player,
        Jumps {
            max: 2,
            ..default()
        },
    )).id();
    let csprites = vec![
        commands.spawn((
            sprites.player.clone(),
            Transform::from_xyz(0.,0.,0.)
        )).id(),
        commands.spawn((
            sprites.player.clone(),
            Transform::from_xyz(50.,0.,0.)
        )).id(),
        commands.spawn((
            sprites.player.clone(),
            Transform::from_xyz(50.,50.,0.)
        )).id(),
    ];
    commands.entity(bird1).add_children(&csprites);
}

fn load_sprites(
    // manages loading of sprite and palette vram data
    mut sprite_loader: NonSendMut<SpriteLoader>,
    // a vector of arc `SpriteVram`s, which is a sprite that is loaded into vram
    // meant to be cloned between objects? for "instantiation"?
    // also managed via SpriteLoader?
    mut sprite_handles: NonSendMut<SpriteHandles>,
    // user created struct holding just the player sprite currently
    mut sprites: NonSendMut<Option<Sprites>>,
) {
    // static GRAPHICS: &agb::display::object::Graphics =
    //     agb::include_aseprite!("./assets/hero.aseprite");
    static BIRD_STUFF: &agb::display::object::Graphics =
        agb::include_aseprite!("./assets/sprites.aseprite");

    // SpriteVram: location of sprite in vram. returned by get_vram_sprite
    // which is also placing the sprite data in vram
    // agb object
    let bird_vram = sprite_loader.get_vram_sprite(BIRD_STUFF.tags().get("bird_idle").sprite(0));
    let pipe_top_left_vram = sprite_loader.get_vram_sprite(BIRD_STUFF.tags().get("pipe_top_left").sprite(0));
    let pipe_top_right_vram = sprite_loader.get_vram_sprite(BIRD_STUFF.tags().get("pipe_top_right").sprite(0));
    let pipe_left_vram = sprite_loader.get_vram_sprite(BIRD_STUFF.tags().get("pipe_left").sprite(0));
    let pipe_right_vram = sprite_loader.get_vram_sprite(BIRD_STUFF.tags().get("pipe_right").sprite(0));
    let pipe_center_vram = sprite_loader.get_vram_sprite(BIRD_STUFF.tags().get("pipe_center").sprite(0));

    // SpriteHandle: render.rs's struct for holding SpriteVram objects
    // bevy_mod_gba object
    let sprite_handle = sprite_handles.add(bird_vram);
    let pipe_top_left_handle = sprite_handles.add(pipe_top_left_vram);
    let pipe_top_right_handle = sprite_handles.add(pipe_top_right_vram);
    let pipe_left_handle = sprite_handles.add(pipe_left_vram);
    let pipe_right_handle = sprite_handles.add(pipe_right_vram);
    let pipe_center_handle = sprite_handles.add(pipe_center_vram);

    // holds sprite graphics data along with metadata
    // bevy_mod_gba object
    let player_sprite = Sprite::new(sprite_handle);
    let pipe_top_left_sprite = Sprite::new(pipe_top_left_handle);
    let pipe_top_right_sprite = Sprite::new(pipe_top_right_handle);
    let pipe_left_sprite = Sprite::new(pipe_left_handle);
    let pipe_right_sprite = Sprite::new(pipe_right_handle);
    let pipe_center_sprite = Sprite::new(pipe_center_handle);

    let ps = PipeSprites {
        top_left: pipe_top_left_sprite,
        top_right: pipe_top_right_sprite,
        left: pipe_left_sprite,
        right: pipe_right_sprite,
        center: pipe_center_sprite,
    };

    // to add more sprites, i think i can either make a new object to add to the
    // ecs, or extend Sprites to hold more stuff. Maybe the former is better
    // but the latter is easier so i'm going to do that.
    *sprites = Some(Sprites {
        player: player_sprite,
        pipe_sprites: ps,
    });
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
    commands.insert_resource(GameManager {
        // pipe_image: pipe_image.clone(),
        window_dimensions: Vec2::new(agb::display::WIDTH as f32, agb::display::HEIGHT as f32),
    });
}

fn log_player_position(
    time: Res<Time>,
) {
    // info!("bleep bloop");
    // info!("{:?}", time.delta_secs());
}

fn position_update(
    mut commands: Commands,
    movers: Query<&mut Transform>,
    velociters: Query<&mut Velocity>,
) {

}

fn update_bird(
    mut commands: Commands,
    player: Single<(&mut Transform, &mut Bird), With<Player> >,
    // player2: Single<(&mut Transform, &mut Bird2), Without<Bird> >,
    time: Res<Time>,
    gamepad: Single<&Gamepad>,
    game_manager: Res<GameManager>,
) {
    // {
    //     let (mut transform, mut bird2) = player2.into_inner();
    //     transform.translation.x = 0.;
    // }
    // player.
    let (mut transform, mut bird) = player.into_inner();
    if gamepad.pressed(GamepadButton::DPadUp) {
        bird.velocity = FLAP_FORCE;
    }
    bird.velocity -= time.delta_secs() * GRAVITY;
    transform.translation.y -= bird.velocity * time.delta_secs();

    let mut dead = false;
    if transform.translation.y >= game_manager.window_dimensions.y {
        dead = true;
    }
    info!("dead: {}", dead);
    // transform.rotation = Quat::from_axis_angle(
    //     Vec3::Z,
    //     f32::clamp(bird.velocity / VELOCITY_TO_ROTATION_RATIO, -90., 90.).to_radians(),
    // );
    if dead {
        transform.translation.y = game_manager.window_dimensions.y/2.;
        bird.velocity = 0.;
        // for (_pipe_transform, entity) in obstacle_query.iter_mut() {
        //     commands.entity(entity).despawn();
        // }
        // let mut rand = rng();
        // spawn_obstacles(
        //     &mut commands,
        //     &mut rand,
        //     game_manager.window_dimensions.x,
        //     &game_manager.pipe_image,
        // );
    }

}
