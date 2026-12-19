#version 330

in vec3 colour;
in float along;
out vec4 pixel;

void main() {
    // Darker at the base, where the foliage shades itself.
    pixel = vec4(colour * mix(0.75, 1.15, along), 1.0);
}
