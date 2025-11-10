/*
Ok a couple of things right now
I'm not really sure what to do when I want to marry together multiple objects
that are represented by canvases. I think I've built this abstraction such that
one image uses one canvas, but for instance right now, I am planning to have the
pipes move around rows of pipe between the top and bottom pipe which means that
a single canvas cant be used to represent it. For it to work right now, multiple
canvases would have to work together to represent a single image. which could be
fine? ECS pushes me towards making everything very flat, and I keep trying to
add more hierarchical structure. I guess this is the same as old people writing
an entire program in a single file? Really the canvas doesn't contain that much
information, just the x and y size of the image. It could be reasonable to
recalculate the size of the canvas.
```
I can attach the rows directly to the obstacle and just rote overwrite their
position. The rows wouldn't need to have canvases (obviously). But the canvas
sizes could be recalculated.
```
^^^ Ok this doesn't work because if I don't attach the rows to the individual
pipes then they won't be flipped around correctly. Anything that needs to move
as part of an object needs to be a child of that object, which is cumbersome
for moving sprites between objects.

So I guess it's looking like this right now:
- Gather and detach the row transforms from both of the pipes in a particular
    obstacle
- figure out how many rows go to each pipe
-- this should be calculated out in advance. The rows are being attached to the
    pipe tops whose true sizes are stored in the canvas.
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
const FLAP_FORCE: f32 = 500./10.;
const GRAVITY: f32 = 2000./10.;
const _VELOCITY_TO_ROTATION_RATIO: f32 = 7.5;
//OBSTACLE
const _OBSTACLE_AMOUNT: i32 = 5;
const _OBSTACLE_WIDTH: f32 = 32.;
const _OBSTACLE_HEIGHT: f32 = 144.;
const _OBSTACLE_VERTICAL_OFFSET: f32 = 30.;
const _OBSTACLE_GAP_SIZE: f32 = 40.;
const _OBSTACLE_SPACING: f32 = 60.;
const _OBSTACLE_SCROLL_SPEED: f32 = 150.;
const _OBSTACLE_MIDPOINT : f32 =  _OBSTACLE_HEIGHT / 2. + _OBSTACLE_GAP_SIZE;

#[derive(Component, Eq, PartialEq)]
enum GameObjectType {
    Bird,
    Obstacle,
    TopPipe,
    BotPipe,
    RowPipe,
}

#[derive(Component)]
#[require(Gravity, Transform)]
struct Player;

#[derive(Component, Default)]
struct Gravity;

struct PipeSprites {
    big_top: Sprite,
}

struct Sprites {
    player: Sprite,
    pipe_sprites: PipeSprites,
}

// one time information handle
#[derive(Resource)]
struct GameManager {
    window_dimensions: Vec2,
}

#[derive(Component)]
struct Bird {
    velocity: f32,
}

#[derive(Component)]
struct Canvas {
    w: f32,
    h: f32,
}

impl Canvas {
    fn size_to_tuple(size: &agb::display::object::Size) -> (f32,f32) {
        match size {
            agb::display::object::Size::S8x8 => (8., 8.),
            agb::display::object::Size::S16x16 => (16., 16.),
            agb::display::object::Size::S32x32 => (32., 32.),
            agb::display::object::Size::S64x64 => (64., 64.),

            agb::display::object::Size::S16x8 => (16., 8.),
            agb::display::object::Size::S32x8 => (32., 8.),
            agb::display::object::Size::S32x16 => (32., 16.),
            agb::display::object::Size::S64x32 => (64., 32.),

            agb::display::object::Size::S8x16 => (8., 16.),
            agb::display::object::Size::S8x32 => (8., 32.),
            agb::display::object::Size::S16x32 => (16., 32.),
            agb::display::object::Size::S32x64 => (32., 64.),
        }
    }

    fn new(sprites: &Vec<(Sprite, Transform)>) -> Self {
        return Canvas::calc_size(sprites)
    }

    fn calc_size(sprite_imgs: &Vec<(Sprite, Transform)>) -> Self {
        let (mut w, mut h) = (0., 0.);
        for sprite_img in sprite_imgs {
            let size = &sprite_img.0.handle.0.upgrade().unwrap().size();
            let loc  = &sprite_img.1;
            let (sprite_x, sprite_y) = Canvas::size_to_tuple(&size);
            w = f32::max(w, sprite_x+loc.translation.x);
            h = f32::max(h, sprite_y+loc.translation.y);
        }
        info!("{} {}", w,h);
        Self {
            w,
            h,
        }
    }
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
    app.add_systems(Startup, (setup_video, load_sprites).chain());
    app.add_systems(Startup, spawn_player.after(load_sprites));
    app.add_systems(Startup, spawn_pipes.after(load_sprites));

    app.add_systems(Startup, setup_level);
    app.add_systems(Startup, timer_init);
    app.add_systems(Startup, update_pipe_height);
    app.add_systems(FixedUpdate, (
            update_bird.in_set(TransformSystem::TransformPropagate),
            pipe_update.in_set(TransformSystem::TransformPropagate),
            timer_tick,
    ));

    app.run();

    loop {}
}

/*
make a sprite container that has hor and vert reversal
new component that holds information about sprite location and attaches the
sprites to the
*/
fn pipe_update(mut pipes: Query<(&mut Transform, &mut GameObjectType)>,
               timer: Res<GameTimer>,
) {
    if timer.frame_tick % 3 == 0 {
        for (mut transform, objtype) in pipes.iter_mut() {
            if objtype.as_ref() == &GameObjectType::Obstacle {
                transform.translation.x -= 1.;
                if transform.translation.x < -32. {
                    transform.translation.x = agb::display::WIDTH as f32;
                }
                info!("{}", transform.translation.x)
            }
        }
    }
}

#[derive(Resource)]
struct GameTimer {
    frame_tick: u32,
}

fn timer_init(mut commands: Commands) {
    commands.insert_resource(GameTimer { frame_tick: 0 } );
}

fn timer_tick(mut timer: ResMut<GameTimer>) {
    timer.frame_tick = timer.frame_tick.wrapping_add(1);
}

fn default_pipe(sprites: &Sprites) -> Vec<(Sprite, Transform)> {
    vec![
            (sprites.pipe_sprites.big_top.clone(),  Transform::from_xyz(0.,0.,0.)),
            (sprites.pipe_sprites.big_top.clone(),  Transform::from_xyz(0.,64.,0.)),
        ]
}

fn update_pipe_height(mut commands: Commands,
                      q: Query<(&mut Canvas, &mut Children)>,) {
    // GameObjectType::Obstacle
}

fn create_pipe(commands: &mut Commands, sprites: &Sprites, top_or_bot: GameObjectType) -> Entity {
    let mut pipe_sprite_info = default_pipe(sprites);
    pipe_sprite_info[1].0.vertical_flipped = true;
    let c = Canvas::new(&pipe_sprite_info);
    // c.v_needs_flip = top_or_bot == GameObjectType::TopPipe;
    let y = if top_or_bot == GameObjectType::TopPipe { -64. } else { agb::display::HEIGHT as f32 - 64. };
    let pipe_parent = commands.spawn((
        Transform::from_xyz(0., y, 0.),
        top_or_bot,
        c,
    )).id();
    let pipe_sprites:Vec<Entity> = pipe_sprite_info.into_iter().map(|simg| {
        commands.spawn((simg.0, simg.1)).id()
    } ).collect();
    // add children to pipe
    commands.entity(pipe_parent).add_children(&pipe_sprites);

    pipe_parent
}

fn spawn_obstacle(mut commands: &mut Commands, sprites: &Sprites, x: f32) -> Entity {
    let topbot = commands.spawn((
        GameObjectType::Obstacle,
        Transform::from_xyz(x, 0., 0.),
    )).id();
    for i in 0..2 {
        let pipe_end = create_pipe(&mut commands, sprites,
            if i == 0 { GameObjectType::TopPipe } else { GameObjectType::BotPipe }
        );

        // add pipe to obstacle
        commands.entity(topbot).add_children(&[pipe_end]);
    }
    topbot
}

// ideally there should be some kind of update function that dynamically
// adds and removes children from these pipes based on their height
fn spawn_pipes(mut commands: Commands, sprites: NonSend<Option<Sprites>>) {
    let num_pipes = 3;

    let sprites = sprites.as_ref().unwrap();
    for i in 0..num_pipes {
        let o = spawn_obstacle(&mut commands, sprites, 100.+(i as f32/num_pipes as f32)*(agb::display::WIDTH+32) as f32);
    }
}

fn spawn_player(mut commands: Commands,
                sprites: NonSend<Option<Sprites>>) {
    let sprites = sprites.as_ref().unwrap();
    let bird1 = commands.spawn((
        Bird { velocity: 0. },
        Transform::from_xyz(40.,0.,0.),
        Player,
    )).id();
    let csprites = vec![
        commands.spawn((
            sprites.player.clone(),
            Transform::from_xyz(0.,0.,0.)
        )).id(),
    ];
    commands.entity(bird1).add_children(&csprites);
}

fn load_sprites(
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

    let bird_vram = sprite_loader.get_vram_sprite(FB_SPRITES.tags().get("dir").sprite(0));

    let sprite_handle = sprite_handles.add(bird_vram);

    let big_pipe_top_vram = sprite_loader.get_vram_sprite(FB_BIG_SPRITES.tags().get("pipe_top").sprite(0));
    let big_pipe_top_handle = sprite_handles.add(big_pipe_top_vram);

    let pipe_sprites = PipeSprites {
        big_top: Sprite::new(big_pipe_top_handle),
    };

    *sprites = Some(Sprites {
        player: Sprite::new(sprite_handle),
        pipe_sprites: pipe_sprites,
    });
}

fn setup_video(mut video: ResMut<Video>) {
    let (_background, mut vram) = video.tiled0();

    vram.set_background_palettes(&[Palette16::new([0xA5A5; 16])]);
}

fn setup_level(
    mut commands: Commands,
) {
    commands.insert_resource(GameManager {
        window_dimensions: Vec2::new(agb::display::WIDTH as f32,
                                     agb::display::HEIGHT as f32),
    });
}

fn update_bird(
    player: Single<(&mut Transform, &mut Bird), With<Player> >,
    time: Res<Time>,
    gamepad: Single<&Gamepad>,
    game_manager: Res<GameManager>,
) {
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
    // info!("dead: {}", dead);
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
