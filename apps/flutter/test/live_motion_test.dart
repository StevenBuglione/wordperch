import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/live/motion.dart';
import 'package:wordperch_playground/reader/voice/live.dart';
import 'package:wordperch_playground/reader/voice/voice_colors.dart';

void run(
  LiveMotion motion,
  LivePhase phase,
  double seconds, {
  double input = 0,
  double output = 0,
}) {
  for (var at = 0.0; at < seconds; at += 1 / 60) {
    motion.advance(1 / 60, phase, input: input, output: output);
  }
}

void main() {
  test('a voice lights the orb quickly and leaves it slowly', () {
    final motion = LiveMotion(voicePalette.first);
    run(motion, LivePhase.listening, .1, input: 1);
    expect(motion.level, greaterThan(.8));
    run(motion, LivePhase.listening, .1);
    expect(motion.level, greaterThan(.5));
    run(motion, LivePhase.listening, 2);
    expect(motion.level, lessThan(.01));
  });

  test('listening starts at the rim and speaking at the heart', () {
    final motion = LiveMotion(voicePalette.first);
    run(motion, LivePhase.listening, 1);
    run(motion, LivePhase.listening, .08, input: 1);
    expect(motion.pose.rim, greaterThan(motion.pose.core));
    run(motion, LivePhase.speaking, 2);
    run(motion, LivePhase.speaking, .08, output: 1);
    expect(motion.pose.core, greaterThan(motion.pose.rim));
  });

  test('the loudest voice never swells the orb past its limit', () {
    final motion = LiveMotion(voicePalette.first);
    run(motion, LivePhase.speaking, 3, output: 5);
    expect(motion.scale, inInclusiveRange(1.03, 1.06));
    motion.still = true;
    expect(motion.scale, 1);
  });

  test('the fluid keeps turning in silence and hurries with a voice', () {
    double turned(double input) {
      final motion = LiveMotion(voicePalette.first);
      run(motion, LivePhase.listening, 1, input: input);
      final before = motion.pose;
      run(motion, LivePhase.listening, 1, input: input);
      expect(motion.pose.drift, greaterThan(before.drift + .4));
      return motion.pose.spin - before.spin;
    }

    expect(turned(0), greaterThan(.45));
    expect(turned(1), greaterThan(turned(0) * 1.6));
  });

  test('reduced motion holds the turn', () {
    final motion = LiveMotion(voicePalette.first)..still = true;
    run(motion, LivePhase.thinking, 2);
    expect(motion.pose.spin, 0);
  });

  test('a voice still glows faintly while the microphone is off', () {
    final motion = LiveMotion(voicePalette.first);
    for (var i = 0; i < 180; i++) {
      motion.advance(
        1 / 60,
        LivePhase.speaking,
        input: 1,
        output: .6,
        muted: true,
      );
    }
    expect(motion.hush, greaterThan(.95));
    expect(motion.life, inInclusiveRange(.4, .6));
  });

  test('a muted orb goes dark and stops moving', () {
    final motion = LiveMotion(voicePalette.first);
    run(motion, LivePhase.listening, 1, input: 1);
    run(motion, LivePhase.muted, 3, input: 1);
    final before = motion.pose.drift;
    run(motion, LivePhase.muted, 1, input: 1);
    expect(motion.life, lessThan(.01));
    expect(motion.level, lessThan(.01));
    expect(motion.pose.drift, closeTo(before, .001));
    expect(motion.scale, closeTo(1, .001));
  });
}
