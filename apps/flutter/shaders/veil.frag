#version 460 core
#include <flutter/runtime_effect.glsl>

precision highp float;

uniform vec2 uSize;
uniform vec4 uPlace;
uniform sampler2D uBehind;

out vec4 fragColor;

const float TURN = 2.39996323;
const int TAPS = 48;

vec4 behind(vec2 spot) {
  vec2 uv = clamp(spot / uSize, vec2(0.0), vec2(1.0));
#ifdef IMPELLER_TARGET_OPENGLES
  uv.y = 1.0 - uv.y;
#endif
  return texture(uBehind, uv);
}

void main() {
  vec2 at = FlutterFragCoord().xy;
  float down = max(0.0, at.y / uPlace.x - uPlace.y) / uPlace.w;
  float reach = uPlace.z * max(0.0, 1.0 - pow(down, 2.6)) * 2.64 * uPlace.x;
  vec4 sum = behind(at);
  float total = 1.0;
  float turn = 0.0;
  for (int i = 0; i < TAPS; i++) {
    float away = sqrt((float(i) + 0.5) / float(TAPS));
    float weight = exp(-2.88 * away * away);
    vec2 spot = at + reach * away * vec2(cos(turn), sin(turn));
    sum += behind(spot) * weight;
    total += weight;
    turn += TURN;
  }
  fragColor = sum / total;
}
