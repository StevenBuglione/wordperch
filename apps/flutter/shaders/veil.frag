#version 460 core
#include <flutter/runtime_effect.glsl>

precision highp float;

uniform vec2 uSize;
uniform vec4 uPlace;
uniform sampler2D uBehind;

out vec4 fragColor;

const float TURN = 2.39996323;
const int TAPS = 20;

void main() {
  vec2 at = FlutterFragCoord().xy;
  float down = at.y / uPlace.x - uPlace.y;
  float blur = uPlace.z * (1.0 - smoothstep(0.0, uPlace.w, down));
  vec4 kept = texture(uBehind, at / uSize);
  if (blur < 0.05) {
    fragColor = kept;
    return;
  }
  float reach = blur * 2.4 * uPlace.x;
  float turn = fract(52.9829189 * fract(dot(at, vec2(0.06711056, 0.00583715)))) * 6.2831853;
  vec4 sum = kept;
  float total = 1.0;
  for (int i = 0; i < TAPS; i++) {
    float out_ = sqrt((float(i) + 0.5) / float(TAPS));
    float weight = exp(-2.88 * out_ * out_);
    vec2 spot = at + reach * out_ * vec2(cos(turn), sin(turn));
    sum += texture(uBehind, clamp(spot / uSize, vec2(0.0), vec2(1.0))) * weight;
    total += weight;
    turn += TURN;
  }
  fragColor = sum / total;
}
