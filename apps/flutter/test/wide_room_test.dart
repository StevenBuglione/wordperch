import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/wide/room.dart';
import 'package:wordperch_playground/ui/adaptive.dart';

String _name(
  double width,
  double height, {
  bool tv = false,
  bool phoneScreen = false,
  bool browser = false,
}) => windowDisplay(
  Size(width, height),
  tv: tv,
  phoneScreen: phoneScreen,
  browser: browser,
).name;

void main() {
  test('large letters read as one page instead of two thin columns', () {
    expect(WideRoom.readsInTwo(1000, null, 22), isTrue);
    expect(WideRoom.readsInTwo(1194, null, 22), isTrue);
    expect(WideRoom.readsInTwo(1194, null, 38), isFalse);
    expect(WideRoom.readsInTwo(1440, null, 38), isFalse);
    expect(WideRoom.readsInTwo(1920, null, 38), isTrue);
  });

  test('a window from 600 points wide gets the wide pages', () {
    for (final browser in const [false, true]) {
      for (final (width, height) in const [
        (600.0, 760.0),
        (834.0, 1194.0),
        (1194.0, 834.0),
        (1440.0, 900.0),
        (1920.0, 1080.0),
      ]) {
        expect(_name(width, height, browser: browser), 'roomy');
      }
      expect(_name(599, 900, browser: browser), 'phone');
      expect(_name(402, 874, browser: browser), 'phone');
      expect(_name(874, 402, browser: browser), 'landscape');
      expect(_name(1440, 420, browser: browser), 'landscape');
    }
  });

  test('a low window narrower than a phone on its side stays upright', () {
    for (final browser in const [false, true]) {
      for (final (width, height) in const [
        (360.0, 340.0),
        (402.0, 380.0),
        (480.0, 400.0),
      ]) {
        expect(_name(width, height, browser: browser), 'phone');
      }
      for (final (width, height) in const [(568.0, 320.0), (667.0, 375.0)]) {
        expect(_name(width, height, browser: browser), 'landscape');
      }
    }
  });

  test('a phone stays a phone when its browser claims more width', () {
    expect(_name(980, 1800, phoneScreen: true, browser: true), 'phone');
  });

  test('a television keeps its own pages', () {
    for (final (width, height) in const [(1920.0, 1080.0), (960.0, 540.0)]) {
      expect(_name(width, height, tv: true), 'tv');
    }
  });

  test('width alone decides what stands beside the page', () {
    const upright = WideRoom(834), sideways = WideRoom(1194);
    const laptop = WideRoom(1440), desktop = WideRoom(1920);
    expect(upright.besides, isFalse);
    expect(sideways.besides, isTrue);
    expect(sideways.menuStarts, isFalse);
    expect(laptop.menuStarts, isTrue);
    expect(laptop.spreadBesideTalk, isFalse);
    expect(desktop.spreadBesideTalk, isTrue);
  });

  test('a low upright window gives the conversation a page of its own', () {
    expect(WideRoom.talks(const Size(834, 1194)), isTrue);
    expect(WideRoom.talks(const Size(834, 700)), isFalse);
    expect(WideRoom.talks(const Size(1194, 700)), isTrue);
  });
}
