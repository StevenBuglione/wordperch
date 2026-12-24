#version 460 core
#include <flutter/runtime_effect.glsl>

precision highp float;

uniform vec2 uSize;
uniform vec4 uPlace;
uniform vec4 uPage;
uniform vec3 uMix;
uniform float uWide;
uniform vec4 uEdge;
uniform vec2 uClear;
uniform float uEnds;
uniform sampler2D uBehind;

out vec4 fragColor;

const vec3 LUMA = vec3(0.2126, 0.7152, 0.0722);
const mat2 TURN = mat2(-0.73736888, 0.67549029, -0.67549029, -0.73736888);
const int TAPS = 28;

vec3 behind(vec2 spot) {
  vec4 edge = uEdge * uPlace.x;
  float below = max(spot.y - edge.w, 0.0);
  vec2 kept = clamp(
      vec2(spot.x, spot.y - 2.0 * below), edge.xy + 0.5, edge.zw - 0.5);
  return texture(uBehind, clamp(kept / uSize, vec2(0.0), vec2(1.0))).rgb;
}

vec3 around(vec2 at) {
  vec2 turn = vec2(uWide * uPlace.x, 0.0);
  vec3 sum = vec3(0.0);
  for (int i = 0; i < TAPS; i++) {
    float share = (float(i) + 0.5) / float(TAPS);
    sum += behind(at + turn * sqrt(-2.0 * log(1.0 - 0.97 * share)));
    turn = TURN * turn;
  }
  return sum / float(TAPS);
}

vec3 softened(vec2 at) {
  vec3 seen = (uMix.x * behind(at) + uMix.y * around(at)) / (uMix.x + uMix.y);
  vec3 apart = seen - uPage.rgb;
  float grey = dot(apart, LUMA);
  return clamp(uPage.rgb + grey + uMix.z * (apart - grey), 0.0, 1.0);
}

float held(float down, float whole, float fall) {
  return 1.0 - smoothstep(0.0, fall, down - whole);
}

float evenly(float down, float whole, float fall) {
  float share = clamp((down - whole) / fall, 0.0, 1.0);
  float full = 1.0 / (1.0 - uEnds), left = 1.0 - share;
  if (share < uEnds) return 1.0 - full * share * share / (2.0 * uEnds);
  if (left < uEnds) return full * left * left / (2.0 * uEnds);
  return 1.0 - full * (share - uEnds * 0.5);
}

void main() {
  vec2 at = FlutterFragCoord().xy;
  float down = at.y / uPlace.x - uPlace.y;
  float page = evenly(down, uPlace.z, uPlace.w) * (1.0 - uMix.x - uMix.y);
  float soft = held(down, uClear.x, uClear.y) * (1.0 - page);
  vec3 shown = page * uPage.rgb + (soft > 0.0 ? soft * softened(at) : vec3(0.0));
  fragColor = vec4(shown, page + soft) * uPage.a;
}
