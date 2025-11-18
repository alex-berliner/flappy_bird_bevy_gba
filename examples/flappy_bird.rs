// useful idea: transform position extension that keeps sprites at the visibility
// border but maintains a global position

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
    display::{HEIGHT, object::SpriteLoader, palette16::Palette16},
    rng::*,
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
use bevy_math::{Rect, Vec3, Vec2};
use bevy_mod_gba::{AgbSoundPlugin, Sprite, SpriteHandles, Video, prelude::*};
use log::info;

//BIRD
const FLAP_FORCE: f32 = 500./10.;
const GRAVITY: f32 = 2000./10.;
const OBSTACLE_AMOUNT: i32 = 3;

#[derive(Component, PartialEq)]
enum GameObjectType {
    Player,
    Obstacle,
    TopPipe,
    BotPipe,
    RowPipe,
}

#[derive(Component)]
struct Obstacle;

#[derive(Component)]
struct Pipe;

#[derive(Component)]
struct PipePart;

struct PipeSprites {
    big_top: Sprite,
}

struct PlayerSprites {
    idle: Sprite,
    flap: Sprite,
}

struct Sprites {
    player: Sprite,
    player_sprites: PlayerSprites,
    pipe_sprites: PipeSprites,
}

#[derive(Component, Debug)]
struct Player {
    velocity: f32,
    dead: bool,
    paused: bool,
}

#[derive(Resource)]
struct GameTimer {
    frame_tick: u32,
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
    app.add_systems(Startup, (init_setup_video, init_load_sprites).chain());
    app.add_systems(Startup, init_spawn_player.after(init_load_sprites));
    app.add_systems(Startup, init_spawn_pipes.after(init_load_sprites));
    app.add_systems(Startup, init_timer);

    app.add_systems(FixedUpdate, (
        update_game_reset_check,
        update_bird_move.in_set(TransformSystem::TransformPropagate),
        update_pipe_move.in_set(TransformSystem::TransformPropagate),
        update_collision_check,
        update_reset_check,
        update_timer_tick,
    ));

    app.run();

    loop {}
}

fn init_load_sprites(
    // SpriteVram: location of sprite in vram. returned by get_vram_sprite
    // which is also placing the sprite data in vram
    // agb object
    mut sprite_loader: NonSendMut<SpriteLoader>,
    // SpriteHandle: render.rs's struct for holding SpriteVram objects
    // bevy_mod_gba object
    mut sprite_handles: NonSendMut<SpriteHandles>,
    // container for sprites loaded into vram
    mut sprites: NonSendMut<Option<Sprites>>,
) {
    static FB_SPRITES: &agb::display::object::Graphics =
        agb::include_aseprite!("./assets/sprites.aseprite");
    static FB_BIG_SPRITES: &agb::display::object::Graphics =
        agb::include_aseprite!("./assets/big_sprite.aseprite");

    let bird_idle_vram = sprite_loader.get_vram_sprite(FB_SPRITES.tags().get("bird_idle").sprite(0));
    let bird_flap_vram = sprite_loader.get_vram_sprite(FB_SPRITES.tags().get("bird_flap").sprite(0));

    let bird_idle_handle = sprite_handles.add(bird_idle_vram);
    let bird_flap_handle = sprite_handles.add(bird_flap_vram);

    let big_pipe_top_vram = sprite_loader.get_vram_sprite(FB_BIG_SPRITES.tags().get("pipe_top").sprite(0));
    let big_pipe_top_handle = sprite_handles.add(big_pipe_top_vram);

    *sprites = Some(Sprites {
        player_sprites: PlayerSprites {
            idle: Sprite::new(bird_idle_handle.clone()),
            flap: Sprite::new(bird_flap_handle),
        },
        player: Sprite::new(bird_idle_handle.clone()),
        pipe_sprites: PipeSprites {
            big_top: Sprite::new(big_pipe_top_handle),
        },
    });
}

fn init_setup_video(mut video: ResMut<Video>) {
    let (_background, mut vram) = video.tiled0();

    vram.set_background_palettes(&[Palette16::new([0xA5A5; 16])]);
}

#[derive(Resource)]
struct BevyRNG {
    rng: RandomNumberGenerator,
}

fn init_timer(mut commands: Commands) {
    commands.insert_resource(GameTimer { frame_tick: 0 } );
    commands.insert_resource(
        BevyRNG {
            rng: RandomNumberGenerator::new()
        }
    );
}

fn get_default_pipe_sprites(sprites: &Sprites) -> Vec<(Sprite, Transform)> {
    vec![
            (sprites.pipe_sprites.big_top.clone(),  Transform::from_xyz(0.,0.,0.)),
            (sprites.pipe_sprites.big_top.clone(),  Transform::from_xyz(0.,64.,0.)),
        ]
}

fn create_pipe(commands: &mut Commands, sprites: &Sprites, top_or_bot: GameObjectType) -> Entity {
    let mut pipe_sprite_info = get_default_pipe_sprites(sprites);
    pipe_sprite_info[1].0.vertical_flipped = true;
    pipe_sprite_info[1].0.visible = false;
    pipe_sprite_info[0].0.visible = false;
    let y = if top_or_bot == GameObjectType::TopPipe { -64. } else { agb::display::HEIGHT as f32 - 64. };
    let pipe_parent = commands.spawn((
        Transform::from_xyz(0., y, 0.),
        top_or_bot,
        Pipe {},
    )).id();
    let pipe_sprites:Vec<Entity> = pipe_sprite_info.into_iter().map(|simg| {
        commands.spawn((
            simg.0,
            simg.1,
            PipePart {},
        )).id()
    } ).collect();
    // add children to pipe
    commands.entity(pipe_parent).add_children(&pipe_sprites);

    pipe_parent
}

fn spawn_obstacle(mut commands: &mut Commands, sprites: &Sprites, x: f32) -> Entity {
    let obstacle_obj = commands.spawn((
        GameObjectType::Obstacle,
        Transform::from_xyz(x, 0., 0.),
        Obstacle {},
    )).id();

    let parts = vec![
        create_pipe(&mut commands, sprites, GameObjectType::TopPipe),
        create_pipe(&mut commands, sprites, GameObjectType::BotPipe),
    ];

    // add pipe to obstacle
    commands.entity(obstacle_obj).add_children(&parts);
    obstacle_obj
}

fn init_spawn_pipes(mut commands: Commands, sprites: NonSend<Option<Sprites>>) {
    let sprites = sprites.as_ref().unwrap();
    for i in 0..OBSTACLE_AMOUNT {
        spawn_obstacle(&mut commands, sprites, 100. + (i as f32/OBSTACLE_AMOUNT as f32)*(agb::display::WIDTH+32) as f32);
    }
}

fn init_spawn_player(mut commands: Commands,
                sprites: NonSend<Option<Sprites>>) {
    let sprites = sprites.as_ref().unwrap();
    let _bird = commands.spawn((
        Player { velocity: 0., dead: false, paused: true },
        Transform::from_xyz(40.,40.,0.),
        sprites.player.clone(),
    )).id();
}

fn update_timer_tick(mut timer: ResMut<GameTimer>) {
    timer.frame_tick = timer.frame_tick.wrapping_add(1);
}

fn update_pipe_move(mut pipes: Query<(&mut Transform, &mut GameObjectType)>,
                    mut rm_rng: ResMut<BevyRNG>,
                    player: Single<&Player>,
                    timer: Res<GameTimer>,
) {
    if !player.paused && timer.frame_tick % 3 == 0 {
        for (mut transform, objtype) in pipes.iter_mut() {
            if objtype.as_ref() == &GameObjectType::Obstacle {
                transform.translation.x -= 1.;
                if transform.translation.x < -32. {
                    transform.translation.x = agb::display::WIDTH as f32;
                    randomize_pipe_height(&mut rm_rng, &mut transform);
                }
            }
        }
    }
}

fn rect_collides(rect_a: &Rect, rect_b: &Rect) -> bool {
    let no_overlap_x = rect_a.max.x < rect_b.min.x || rect_a.min.x > rect_b.max.x;
    let no_overlap_y = rect_a.max.y < rect_b.min.y || rect_a.min.y > rect_b.max.y;
    !(no_overlap_x || no_overlap_y)
}

fn update_collision_check(
    q_player: Single<(&Transform, &mut Player)>,
    q_pipepart_gt: Query<&mut GlobalTransform, (With<PipePart>, Without<Player>) >,
) {
    let (transform, mut bird) = q_player.into_inner();
    let bird_loc = transform.translation;
    let bird_box = Rect{
        min:Vec2 { x: bird_loc.x, y: bird_loc.y },
        max:Vec2 { x: bird_loc.x+8., y: bird_loc.y+8. },
    };
    for transform in q_pipepart_gt {
        let loc = transform.translation();
        let pipe_box = Rect {
            min: Vec2 { x: loc.x, y: loc.y },
            max: Vec2 { x: loc.x + 32., y: loc.y + 64. },
        };
        if rect_collides(&bird_box, &pipe_box) {
            bird.dead = true;
        }
    }
    if bird_loc.y < 0. || bird_loc.y-8. > HEIGHT as f32 {
        bird.dead = true;
    }
}

fn update_bird_move(
    bird: Single<(&mut Transform, &mut Player)>,
    time: Res<Time>,
    gamepad: Single<&Gamepad>,
) {
    let (mut transform, mut bird) = bird.into_inner();
    if gamepad.pressed(GamepadButton::DPadUp) {
        bird.velocity = FLAP_FORCE;
    }

    if !bird.paused {
        bird.velocity -= time.delta_secs() * GRAVITY;
        transform.translation.y -= bird.velocity * time.delta_secs();
    }
}

fn update_game_reset_check(
    bird: Single<(&mut Transform, &mut Player), (Without<Obstacle>, Without<PipePart>)>,
    mut q_pipe_parts: Query<&mut Sprite, (Without<Obstacle>, With<PipePart>)>,
    mut q_obstacle_transforms: Query<&mut Transform, (With<Obstacle>, Without<PipePart>)>,
    mut rm_rng: ResMut<BevyRNG>,
    s_gamepad: Single<&Gamepad, (Without<Obstacle>, Without<PipePart>)>,
    r_timer: Res<GameTimer>,
) {
    let (mut transform, mut bird) = bird.into_inner();
    if bird.paused && s_gamepad.pressed(GamepadButton::DPadUp) {
        rm_rng.as_mut().rng = RandomNumberGenerator::new_with_seed([1,1,1,r_timer.frame_tick]);
        for mut part in q_pipe_parts.iter_mut() {
            part.as_mut().visible = true;
        }
        for mut t in q_obstacle_transforms.iter_mut() {
            randomize_pipe_height(&mut rm_rng, &mut t);
        }
        bird.paused = false;
    }
}

fn update_bird_img(bird: Single<(&mut Player, &mut Sprite)>,
                    sprites: NonSend<Option<Sprites>>) { }

fn reset_player(transform: &mut Transform, bird: &mut Player) {
    info!("reset");
    transform.translation.x = 40.;
    transform.translation.y = 40.;
    bird.dead = false;
    bird.velocity = 0.;
}

fn randomize_pipe_height(rm_rng: &mut BevyRNG, t: &mut Transform) {
    let rng = &mut rm_rng.rng;
    let z = (rng.r#gen() as i8)/4;
    t.translation.y = z as f32;
}

fn update_reset_check(
    mut s_player: Query<(&mut Transform, &mut Player), (With<Player>, Without<Obstacle>, Without<Pipe>, Without<PipePart>)>,
    mut q_pipe_parts: Query<&mut Sprite, (Without<Obstacle>, With<PipePart>)>,
    mut q_obstacles: Query<(&Obstacle, &mut Transform)>,
    mut rm_rng: ResMut<BevyRNG>,
) {
    let Ok((mut t, mut p)) = s_player.single_mut() else { return; };

    if p.dead {
        p.paused = true;
        for mut part in q_pipe_parts.iter_mut() {
            part.as_mut().visible = false;
        }
        reset_player(t.as_mut(), p.as_mut());
        for (i, (_, mut t)) in q_obstacles.iter_mut().enumerate() {
            // randomize_pipe_height
            t.translation.x = 100.+(i as f32/OBSTACLE_AMOUNT as f32)*(agb::display::WIDTH+32) as f32;
            randomize_pipe_height(&mut rm_rng, &mut t);
        }
    }
}