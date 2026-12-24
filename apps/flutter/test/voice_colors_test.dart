import 'dart:convert';
import 'dart:io';
import 'dart:math' as math;
import 'dart:typed_data';

import 'package:flutter/painting.dart' show HSLColor;
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart' show Json;
import 'package:wordperch_playground/domain/loudness.dart';
import 'package:wordperch_playground/reader/live/motion.dart';
import 'package:wordperch_playground/reader/voice/live.dart';
import 'package:wordperch_playground/reader/voice/voice_colors.dart';
import 'package:wordperch_playground/ui/orb_light.dart';

List<String> shipped(String plugin) {
  final file = File('../../plugins/harnesses/$plugin/plugin.json');
  final manifest = jsonDecode(file.readAsStringSync()) as Json;
  final voices = (manifest['harness'] as Json)['voices'] as List;
  return [for (final voice in voices.cast<Json>()) voice['id'] as String];
}

void main() {
  for (final plugin in ['codex', 'antigravity']) {
    test('every $plugin voice has its own colour, unlike the next one', () {
      final voices = shipped(plugin);
      final colors = giveColors(voices).values.toList();
      expect(colors.toSet(), hasLength(voices.length));
      for (var i = 1; i < colors.length; i++) {
        expect(
          colorsApart(colors[i - 1], colors[i]),
          greaterThan(.14),
          reason: '${voices[i - 1]} beside ${voices[i]}',
        );
      }
    });
  }

  test('the familiar voice keeps the familiar colour', () {
    expect(giveColors(shipped('codex'))['marin'], voicePalette.first);
    expect(giveColors(['Cedar', 'Marin'])['Marin'], voicePalette.first);
    expect(voiceColors(null, null), voicePalette.first);
  });

  test('voices added at the end never repaint the ones before them', () {
    final voices = shipped('antigravity');
    final before = giveColors(voices);
    final after = giveColors([...voices, 'newcomer', 'another']);
    for (final voice in voices) {
      expect(after[voice], before[voice]);
    }
  });

  test('a service with more voices than pairs still repeats none', () {
    final voices = [for (var i = 0; i < 90; i++) 'voice-$i'];
    expect(giveColors(voices).values.toSet(), hasLength(90));
  });

  test('a new voice blends in, even muted or with motion reduced', () {
    for (final (still, muted) in [
      (false, false),
      (true, false),
      (true, true),
    ]) {
      final motion = LiveMotion(voicePalette[0])..still = still;
      bool step(double seconds) => motion.advance(
        seconds,
        muted ? LivePhase.muted : LivePhase.listening,
        input: 0,
        output: 0,
        muted: muted,
      );
      for (var i = 0; i < 400; i++) {
        step(1 / 30);
      }
      motion.wear(voicePalette[4]);
      expect(step(.3), isTrue);
      expect(motion.colors, isNot(anyOf(voicePalette[0], voicePalette[4])));
      final halfway = motion.colors;
      motion.wear(voicePalette[7]);
      step(.001);
      expect(colorsApart(motion.colors, halfway), lessThan(.01));
      step(1);
      expect(motion.colors, voicePalette[7]);
    }
  });

  test('a blend turns through colours and never through grey', () {
    for (final from in voicePalette) {
      for (final to in voicePalette) {
        final middle = HSLColor.fromColor(blendOrb(from, to, .5).second);
        final least = math.min(
          HSLColor.fromColor(from.second).saturation,
          HSLColor.fromColor(to.second).saturation,
        );
        expect(middle.saturation, greaterThan(least - .02));
      }
    }
  });

  test('loudness follows the sound and is silent outside it', () {
    Uint8List pcm(List<int> values) =>
        Int16List.fromList(values).buffer.asUint8List();
    final loud = Loudness(
      pcm([
        for (var i = 0; i < 2400; i++) 0,
        for (var i = 0; i < 2400; i++) i.isEven ? 9000 : -9000,
      ]),
    );
    expect(loud.at(const Duration(milliseconds: 40)), 0);
    expect(loud.at(const Duration(milliseconds: 140)), greaterThan(.9));
    expect(loud.at(const Duration(seconds: 3)), 0);
    expect(Loudness(Uint8List(1)).at(Duration.zero), 0);
  });
}
