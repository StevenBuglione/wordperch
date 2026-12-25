import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/wide/room.dart';
import 'package:wordperch_playground/ui/adaptive.dart';

Future<Display> _shown(
  WidgetTester tester,
  Size window, {
  bool tv = false,
  bool roomy = false,
}) async {
  late Display found;
  await tester.pumpWidget(
    MediaQuery(
      data: MediaQueryData(size: window),
      child: DisplayScope(
        tv,
        roomy: roomy,
        child: Builder(
          builder: (context) {
            found = displayOf(context);
            return const SizedBox();
          },
        ),
      ),
    ),
  );
  return found;
}

void main() {
  testWidgets('the wide draft stays away until a screen asks for it', (
    tester,
  ) async {
    for (final window in const [Size(1194, 834), Size(1440, 900)]) {
      expect((await _shown(tester, window)).roomy, isFalse);
      expect((await _shown(tester, window, roomy: true)).roomy, isTrue);
    }
    for (final window in const [Size(402, 874), Size(874, 402)]) {
      expect((await _shown(tester, window, roomy: true)).roomy, isFalse);
    }
    const tv = Size(1920, 1080);
    expect((await _shown(tester, tv, tv: true, roomy: true)).roomy, isFalse);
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
