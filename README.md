# moth-gen

Procedural moths in Rust. 23 species, all modeled on real ones.

![reel](media/reel.gif)

Wings are drawn as individual scales, around 300k strokes per moth. Each scale takes one color from the pattern under it, so spots get grainy edges like on a real wing. Fur is the same strokes, just longer.

I placed the outlines and patterns by hand, looking at museum photos. A small Python script then adjusts the colors to match.

![species](media/species.png)

The patterns are in `src/species`, scales and fur in `src/pelt.rs`.

Reference photos are by Didier Descouens, [Muséum de Toulouse](https://commons.wikimedia.org/wiki/Category:Muséum_de_Toulouse_collection_of_Lepidoptera), CC BY-SA. They aren't included here.

Same idea with other insects: [ladybug-gen](https://github.com/tantaneity/ladybug-gen), [dragonfly-gen](https://github.com/tantaneity/dragonfly-gen)
