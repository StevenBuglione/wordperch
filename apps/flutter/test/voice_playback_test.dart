import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/voice_playback.dart';

Uint8List sound(int milliseconds, {int sample = 0}) {
  final pcm = ByteData(milliseconds * 48);
  for (var i = 0; i < pcm.lengthInBytes; i += 2) {
    pcm.setInt16(i, sample, Endian.little);
  }
  return pcm.buffer.asUint8List();
}

void main() {
  test('how much of an answer was heard follows the clock', () {
    final clock = PlayClock();
    expect(clock.heard(5), 0);
    clock.add(1, sound(1000), 100);
    clock.add(1, sound(1000), 150);
    expect(clock.heard(100), 0);
    expect(clock.heard(600), .25);
    expect(clock.heard(9000), 1);
  });

  test('a gap while sound was late is not counted as heard', () {
    final clock = PlayClock();
    clock.add(1, sound(1000), 0);
    clock.add(1, sound(1000), 3000);
    expect(clock.heard(3000), .5);
    expect(clock.heard(3500), .75);
  });

  test('a new answer waits for the one before it and is counted by itself', () {
    final clock = PlayClock();
    clock.add(1, sound(1000), 0);
    clock.add(2, sound(1000), 100);
    expect(clock.heard(900), 0);
    expect(clock.heard(1500), .5);
    clock.clear();
    expect(clock.heard(1500), 0);
  });

  test('levels run from silence to full and follow what is playing', () {
    expect(loudness(Uint8List(0)), 0);
    expect(loudness(sound(10)), 0);
    expect(loudness(sound(10, sample: 33)), closeTo(0, .01));
    expect(loudness(sound(10, sample: 3277)), closeTo(2 / 3, .01));
    expect(loudness(sound(10, sample: -32768)), 1);
    final clock = PlayClock();
    clock.add(1, sound(100), 0);
    clock.add(1, sound(100, sample: -32768), 0);
    expect(clock.level(50), 0);
    expect(clock.level(150), 1);
    expect(clock.level(200), 0);
  });

  test('a meter holds over a late chunk and never falls behind', () {
    final clock = PlayClock(holds: 240, behind: 300);
    final loud = sound(100, sample: -32768);
    clock.add(0, loud, 0);
    expect(clock.level(250), 1);
    expect(clock.level(340), 0);
    clock.add(0, sound(1000, sample: 33), 400);
    clock.add(0, loud, 410);
    expect(clock.level(410), 1, reason: 'the old backlog is dropped');
    clock.stop(410);
    expect(clock.quiet(450), isTrue);
  });

  test('only whole words that were heard are kept', () {
    const said = 'Mara left the key.';
    expect(heardPart(said, 1), said);
    expect(heardPart(said, .5), 'Mara left');
    expect(heardPart(said, .4), 'Mara');
    expect(heardPart(said, .1), '');
    expect(heardPart(said, 0), '');
    expect(heardPart('川辺に鍵を置いた', .5), '川辺に鍵');
    expect(heardPart('🔑🔑', .25), '');
  });
}
