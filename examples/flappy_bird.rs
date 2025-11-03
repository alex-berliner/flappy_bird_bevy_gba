/*
on sprite rendering:
something the bevy_mod_gba library doesn't seem to have is a way to represent
larger images that are composed of sprites. Here are the things I believe need
to be considered to do this:
- sprites can be any size w/h [8,16,32,64]
- sprites must be at the least able to be flipped horizontally and vertically
-- rotation would be good too but that can come later
-- care needs to be exercised to make a system that will appropriately flip
    sprites while maintaining their original look. on a per-sprite level,
    there is no difference in the "ordering" of v and h (they're flags anyway).
    but if there were an image made of multiple sprites, then it doesn't matter
    i think.
--- consider rotating an L
    ═║╔╗╚╝╠╬╣╩╦
    ─│┌┐└┘ ┴┤┬├┼
    normal   | vertical | horizontal | H then V         | V then H
    ┌─────┐  | ┌─────┐  | ┌─────┐    | ┌─────┐  ┌─────┐ | ┌─────┐  ┌─────┐
    │║    │  | │     │  | │    ║│    | │    ║│  │     │ | │     │  │     │
    │║    │  | │     │  | │    ║│    | │    ║│  │     │ | │     │  │     │
    │╚═   │  | │╔═   │  | │   ═╝│    | │   ═╝│->│   ═╗│ | │╔═   │->│   ═╗│
    │     │  | │║    │  | │     │    | │     │  │    ║│ | │║    │  │    ║│
    │     │  | │║    │  | │     │    | │     │  │    ║│ | │║    │  │    ║│
    └─────┘  | └─────┘  | └─────┘    | └─────┘  └─────┘ | └─────┘  └─────┘
    both transformations are the same
---- how does this extend to non-uniform sized images though?
- the ecs system guides me towards inserting the sprites as individual children
    components of one multi-sprite parental owner. this is actually convenient
    for updating all of their positions as a group because the children's
    transforms inherit the change in position of the parent. But it makes it
    inconvenient to do more complex operations on the children because it
    becomes cumbersome to identify the individual children as they relate to the
    parent.
-- solutions:
    - insert every sprite individually and attempt to find and collate them when
        they need to be moved
        - pros:
            takes advantage of ecs' movement hierarchy
        - cons:
            dont know how to reconstruct movement
-- it would be convenient to keep the children sprites as a single entity. is it
    possible to override the global -> local transform updating so that it can
    be applied to children entities?
-- it should be easy to add and remove sprites from an image
--- for instance, sprite swapping is often used to perform animations; adding
    rows of sprites would be nice for efficiently changing the height of the
    pipes
*/
/*
moving a sprite inside a "canvas"
    ═║╔╗╚╝╠╬╣╩╦
    ─│┌┐└┘ ┴┤┬├┼
    normal        | horizontal
      0123456789  |   0123456789
     ┌──────────┐ |  ┌──────────┐
    0│╔╗        │ | 0│        ╔╗│
    1│╚╝        │ | 1│        ╚╝│
    2│          │ | 2│          │
    3│          │ | 3│          │
    4│          │ | 4│          │
    5│          │ | 5│          │
    6│          │ | 6│          │
    7│          │ | 7│          │
    8│          │ | 8│          │
    9│          │ | 9│          │
     └──────────┘ |  └──────────┘
    all:
        canvas.size.x == 10
        canvas.size.y == 10
    normal:
        sprites[0].pos.x == 0
        sprites[0].pos.y == 0
        sprites[0].size.x == 2
        sprites[0].size.y == 2
    hflip: change x pos
        sprites[0].pos.x == (canvas.size.x - sprites[0].size.x) -> (10-2) -> 8
        sprites[0].pos.x == (canvas.size.x - sprites[0].size.x) -> (10-8) -> 2
        sprites[0].pos.y == 0
    vflip: change y pos
        sprites[0].pos.x == 0
        sprites[0].pos.y == (canvas.size.y - sprites[0].size.y) -> (10-2) -> 8
        sprites[0].pos.y == (canvas.size.y - sprites[0].size.y) -> (10-8) -> 2
calculate canvas size: "canvas"
    ═║╔╗╚╝╠╬╣╩╦
    ─│┌┐└┘ ┴┤┬├┼
    normal    | horizontal
      012345  |   012345
     ┌──────┐ |  ┌──────┐
    0│╔╗    │ | 0│    ╔╗│
    1│╚╬╗   │ | 1│   ╔╬╝│
    2│╔╩╩╗  │ | 2│  ╔╩╩╗│
    3│╚══╝  │ | 3│  ╚══╝│
    4│      │ | 4│      │
    5│      │ | 5│      │
     └──────┘ |  └──────┘
    cannot calculate canvas size based on size of components; must be static.
    size to h and v flip over must be static or else canvas size will always
    equal content size
    this seems like a fine concession for most images considering this is only
    even potentially problematic for on the fly generated images.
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

#[derive(Component, PartialEq)]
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
/*
// use this as the image metadata container.
// don't store the children in this container. just init the x and y and look
// for the children of the canvas at runtime
// #[derive(Component)]
// struct Canvas {
//     x: f32,
//     y: f32,
//     hflip: bool,
//     vflip: bool,
// } */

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

// use this as the image metadata container.
// don't store the children in this container. just init the x and y and look
// for the children of the canvas at runtime
struct SpriteImg {
    s: Sprite,
    t: Transform,
}
#[derive(Component)]
struct Canvas {
    x: f32,
    y: f32,
    h_flipped: bool,
    v_flipped: bool,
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
    fn new(sprites: &Vec<SpriteImg>) -> Self {
        return Canvas::calc_size(sprites)
    }
    fn calc_size(sprites: &Vec<SpriteImg>) -> Self {
        let (mut x, mut y) = (0., 0.);
        for si in sprites {
            let size = &si.s.handle.0.upgrade().unwrap().size();
            let loc  = &si.t;
            let (sprite_x, sprite_y) = Canvas::size_to_tuple(&size);
            x = f32::max(x, sprite_x+loc.translation.x);
            y = f32::max(y, sprite_y+loc.translation.y);
        }
        info!("{} {}", x,y);
        Self {
            x,
            y,
            h_flipped: false,
            v_flipped: false,
        }
    }
    fn flip_h(&mut self, transf: &mut Mut<'_, bevy::prelude::Transform>,
            sprite: &mut Mut<'_, Sprite>) {
        transf.translation.x = self.x - transf.translation.x;
        sprite.horizontal_flipped = !sprite.horizontal_flipped;
    }
    fn flip_v(&self, transf: &mut Mut<'_, bevy::prelude::Transform>,
            sprite: &mut Mut<'_, Sprite>) {
        transf.translation.y = self.y - transf.translation.y;
        sprite.vertical_flipped = !sprite.vertical_flipped;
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
    app.add_systems(Startup, timer_init);
    app.add_systems(FixedUpdate, (
            update_bird.in_set(TransformSystem::TransformPropagate),
            position_update,
            pipe_update.in_set(TransformSystem::TransformPropagate),
            timer_tick,
    ));

    app.run();

    loop {}
}

#[derive(Resource)]
struct GameTimer {
    frame_tick: u32,
}

fn timer_init(mut commands: Commands) {
    commands.insert_resource(GameTimer { frame_tick: 0 } );
}

fn timer_tick(
        mut timer: ResMut<GameTimer>,
    ) {
    timer.frame_tick = timer.frame_tick.wrapping_add(1);
}

// #[derive(Component)]
// struct Image {
//     sprites: Vec<Vec<Sprite>>,
// }

/*
make a sprite container that has hor and vert reversal
new component that holds information about sprite location and attaches the
sprites to the
*/
fn pipe_update(pipes: Query<(&mut Transform, &mut Canvas, &mut Children, &GameObjectType)>,
               mut child_transforms: Query<(&mut Transform, &mut Sprite), Without<GameObjectType>>,
               timer: Res<GameTimer>,
) {
    info!("tick: {}", timer.frame_tick);
    if timer.frame_tick % 30 == 0 {
        for (transform, mut canvas, children, objtype) in pipes {
            for child_entity in children.iter() {
                if let Ok((mut child_transform, mut child_sprite)) = child_transforms.get_mut(child_entity) {
                    canvas.flip_h(&mut child_transform, &mut child_sprite);
                    canvas.flip_v(&mut child_transform, &mut child_sprite);
                }
            }
        }
    }
}

// ideally there should be some kind of update function that dynamically
// adds and removes children from these pipes based on their height
fn spawn_pipe(mut commands: Commands,
              sprites: NonSend<Option<Sprites>>) {
    let sprites = sprites.as_ref().unwrap();
    for i in 0..1 {
        let pipe_sprite_info = vec![
            SpriteImg { s: sprites.pipe_sprites.top_left.clone(), t: Transform::from_xyz(0.,0.,0.), },
            SpriteImg { s: sprites.pipe_sprites.center.clone(), t: Transform::from_xyz(8.,0.,0.), },
            SpriteImg { s: sprites.pipe_sprites.top_right.clone(), t: Transform::from_xyz(16.,0.,0.), },
            SpriteImg { s: sprites.pipe_sprites.left.clone(), t: Transform::from_xyz(0.,8.,0.), },
            SpriteImg { s: sprites.pipe_sprites.center.clone(), t: Transform::from_xyz(8.,8.,0.), },
            SpriteImg { s: sprites.pipe_sprites.right.clone(), t: Transform::from_xyz(16.,8.,0.), },
        ];
        let mut c = Canvas::new(&pipe_sprite_info);
        c.x -= 8.;
        c.y -= 8.;
        let mut pt = Transform::from_xyz(0.,32.*(i as f32),0.);
        let pipe_parent = commands.spawn((
            pt,
            GameObjectType::BotPipe,
            c,
        )).id();
        let pipe_sprites:Vec<Entity> = pipe_sprite_info.into_iter().map(|simg| {
            commands.spawn((simg.s, simg.t)).id()
        } ).collect();
        commands.entity(pipe_parent).add_children(&pipe_sprites);
    }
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
    let mut s0 = sprites.player.clone();
    let mut s1 = sprites.player.clone();
    s1.vertical_flipped = true;
    let mut s2 = sprites.player.clone();
    s2.horizontal_flipped = true;
    let mut s3 = sprites.player.clone();
    s3.vertical_flipped = true;
    s3.horizontal_flipped = true;
    let csprites = vec![
        commands.spawn((
            s0,
            Transform::from_xyz(0.,0.,0.)
        )).id(),
        commands.spawn((
            s1,
            Transform::from_xyz(50.,0.,0.)
        )).id(),
        commands.spawn((
            s2,
            Transform::from_xyz(0.,50.,0.)
        )).id(),
        commands.spawn((
            s3,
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
    let bird_vram = sprite_loader.get_vram_sprite(BIRD_STUFF.tags().get("dir").sprite(0));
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
