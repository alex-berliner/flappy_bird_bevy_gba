// part of bevy_mod_gba crate

// Sets up a rendering subsystem.
pub struct AgbRenderPlugin;

// contains a vector of arc `SpriteVram`s.
// can insert and retrieve sprite handles from vram
// interestingly doesnt contain SpriteHandle(s)
pub struct SpriteHandles {

/// "Handle to a stored sprite."
// a "weak" reference to a SpriteVram. weak references are arcs but do not own
// the resource
// described by Sprite as the "sprite graphics data"
pub struct SpriteHandle(Weak<agb::display::object::SpriteVram>);

// contains various render information about the sprite including its location,
// rendering mode, visibility, and priority.
// stores the location via `SpriteHandle`.
pub struct Sprite {

//
pub struct Video(agb::display::video::Video);

//
pub struct WindowDist(agb::display::WindowDist);

//
pub struct BlendDist(agb::display::BlendDist);