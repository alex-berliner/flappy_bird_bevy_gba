// part of agb crate

// dont know but its only data is
// impl_zst_allocator!(SpriteAllocator, SPRITE_ALLOCATOR);
pub struct SpriteAllocator;

// not commented
pub struct PaletteAllocator;

// a pointer to a sprite in *ROM*
struct SpriteId(usize);

// a pointer to a palette in *ROM*
struct PaletteId(usize);

// holds loading of sprites and palettes (in ram or rom?)
// - contains ID -> VramData hashmaps for both, so probably ram
pub struct SpriteLoader {

// appears to be a pointer type for representing the location of sprites and
// palettes in vram
struct Location(usize);

// contains a pointer (Location usize) that points to a palette in vram
struct PaletteVramData {

// reference counted version of PaletteVramData. many different parts of the
// program may use a palette for something (is this actually true?), but if
// they were to just access the PaletteVramData directly, then the program
// would not know how many things are accessing it, and would not be able to
// ever automatically free the resource. so does that. im skeptical of the
// safety of using this on an embedded platform. i guess it's idiomatic if i
// wanted to make sure the palette stays in memory by just maintaing a reference
// to it
pub struct PaletteVram {

// counted references to sprite in vram. see PaletteVram
pub struct SpriteVram {

// as with PaletteVramData, stores a pointer to the sprite's location in vram.
// but also has a Size and PaletteVram field. size refers to the dimensions of
// the sprite; [8,16,32,64] for x and y
// it's interesting that it stores a PaletteVram but i guess it makes sense.
// i'm not sure if it's 100% efficient for each sprite to have a handle to its
// palette but it probably works well so whatever, i'm not sure
struct SpriteVramData {

// appears to be the method for creating sprites at runtime. seems to be the
// dynamic analog to SpriteVramData.
// owns a data: `Box<[u16], SpriteAllocator>`, which places on the heap a
// u16 array that presumably stores the sprite data. has methods to individually
// set pixels
pub struct DynamicSprite {
