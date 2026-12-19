#version 330

// Widens each card into a kite of two triangles that faces the camera. The library decides where a
// card lies; only its outline, its facing and its colours are decided here.

layout(location = 0) in vec2 corner;     // same six for every card: along, side
layout(location = 1) in vec3 cardBase;   // from here down: one per card
layout(location = 2) in vec3 cardTip;
layout(location = 3) in float cardWidth;
layout(location = 4) in vec4 cardTraits; // part, year, shade, fading

uniform mat4 mvp;            // the plant's spin, then the camera
uniform vec2 halfViewport;   // in pixels
uniform float pixelsPerUnit; // how tall one centimetre is at distance 1

out vec3 colour;
out float along;

const float LEAF = 3.0, BUD = 4.0;

vec3 colourOf(float part, float year, float shade, bool fading) {
    if (part == LEAF) return mix(vec3(0.20, 0.36, 0.11), vec3(0.45, 0.62, 0.22), shade);
    if (part == BUD) return vec3(0.68, 0.57, 0.42);
    if (fading) return vec3(0.60, 0.50, 0.20);
    vec3 young = vec3(0.52, 0.62, 0.22), old = vec3(0.16, 0.31, 0.14);
    return mix(young, old, min(year, 1.0)) * (0.8 + 0.45 * shade);
}

void main() {
    // How far along the kite is widest: flora.h gives it with the part ids.
    float part = cardTraits.x;
    float widest = part == LEAF ? 0.4 : part == BUD ? 0.3 : 0.0;
    along = mix(corner.x, widest, abs(corner.y));

    // Both ends on the screen, and the way between them in pixels.
    vec4 base = mvp * vec4(cardBase, 1.0);
    vec4 tip = mvp * vec4(cardTip, 1.0);
    vec2 axis = (tip.xy / tip.w - base.xy / base.w) * halfViewport;

    // Sideways on the screen is toward nobody: so the kite faces the camera. A card that points
    // straight at it has no sideways, and any will do.
    float size = length(axis);
    vec2 across = size > 1e-4 ? vec2(-axis.y, axis.x) / size : vec2(1.0, 0.0);

    // Half its width, but half a pixel at least, so far needles don't flicker.
    vec4 position = mix(base, tip, along);
    float reach = max(0.5 * cardWidth * pixelsPerUnit / position.w, 0.5);
    position.xy += across * corner.y * reach / halfViewport * position.w;
    gl_Position = position;
    colour = colourOf(part, cardTraits.y, cardTraits.z / 255.0, cardTraits.w > 0.5);
}
