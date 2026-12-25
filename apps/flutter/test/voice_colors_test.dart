import 'dart:convert';
import 'dart:io';
import 'dart:math' as math;
import 'dart:typed_data';

import 'package:flutter/painting.dart' show Color, HSLColor;
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart' show Json;
import 'package:wordperch_playground/domain/loudness.dart';
import 'package:wordperch_playground/reader/live/motion.dart';
import 'package:wordperch_playground/reader/voice/live.dart';
import 'package:wordperch_playground/reader/voice/voice_colors.dart';
import 'package:wordperch_playground/ui/orb_light.dart';

const approvedPairs = [
  'c2ac61 40b4b3',
  'e76a9c 7e45d3',
  'ebcf47 da541b',
  '6cd1e5 215ade',
  'f0a266 c43198',
  'b0db4d 389f45',
  'ef8261 c7233f',
  '68d4ad 423ecc',
  'e0527c d38e17',
  'b191e8 219fde',
  '71b9ea 8c2d9f',
  '5fb1e7 21a16e',
  'aa94e6 d25683',
  '5ccc94 94a121',
  'ee7e68 3589e9',
  'e788a8 b6622b',
  'e77eb6 22afbf',
  '50cfe2 902bd4',
  'f78045 c430cf',
  'f3945e e1b114',
  'ed9345 33a389',
  '66b1ea c95ec2',
  'e580e5 1f32e0',
  '6ecfb1 de6f54',
  'a8d3f0 db8089',
  'f1a7cc 8093d0',
  'd583e2 9e1a65',
  'ad7be0 91b62b',
];

const approvedVoices = {
  'codex': {
    'juniper': 7,
    'maple': 18,
    'spruce': 25,
    'ember': 6,
    'vale': 27,
    'breeze': 24,
    'arbor': 17,
    'sol': 26,
    'cove': 23,
    'marin': 0,
    'aube': 8,
    'bubbie': 16,
    'haetsal': 13,
    'hanul': 9,
    'himari': 1,
    'leher': 3,
    'miko': 2,
    'neer': 19,
    'porto': 10,
    'rindo': 22,
    'rio': 4,
    'rivage': 11,
    'selva': 12,
    'sonna': 5,
    'tinta': 14,
    'viola': 15,
  },
  'antigravity': {
    'Fola': 1,
    'Arlo': 20,
    'Cleo': 27,
    'Finn': 14,
    'Gero': 24,
    'Lora': 11,
    'Neno': 17,
    'Olin': 19,
    'Tari': 6,
  },
};

List<String> shipped(String plugin) {
  final file = File('../../plugins/contract-fixtures/wordperch-$plugin.json');
  final manifest = jsonDecode(file.readAsStringSync()) as Json;
  final voices = (manifest['harness'] as Json)['voices'] as List;
  return [for (final voice in voices.cast<Json>()) voice['id'] as String];
}

void main() {
  test('the approved pairs stay exactly as they are', () {
    String hex(Color color) =>
        (color.toARGB32() & 0xffffff).toRadixString(16).padLeft(6, '0');
    expect([
      for (final (:first, :second) in voicePalette)
        '${hex(first)} ${hex(second)}',
    ], approvedPairs);
  });

  test('no shipped voice ever changes its approved color', () {
    for (final MapEntry(key: plugin, value: approved)
        in approvedVoices.entries) {
      final given = giveColors(shipped(plugin));
      for (final MapEntry(key: voice, value: pair) in approved.entries) {
        expect(given[voice], voicePalette[pair], reason: '$plugin $voice');
      }
    }
  });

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
