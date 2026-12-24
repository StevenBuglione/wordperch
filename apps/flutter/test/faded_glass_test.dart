import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/faded_glass.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';

import 'support/faded_glass.dart';

const _glass = GlassSurface(child: SizedBox.square(dimension: 44));

Future<Set<String>> _found(WidgetTester tester, Widget child) async {
  await tester.pumpWidget(
    MaterialApp(
      home: ColoredBox(color: Colors.white, child: child),
    ),
  );
  return fadedGlass(tester);
}

void main() {
  for (final (name, faded) in [
    ('an Opacity', const Opacity(opacity: .5, child: _glass)),
    (
      'a FadeTransition',
      const FadeTransition(opacity: AlwaysStoppedAnimation(.5), child: _glass),
    ),
    (
      'an AnimatedOpacity',
      const AnimatedOpacity(
        opacity: 1,
        duration: Duration(milliseconds: 100),
        child: _glass,
      ),
    ),
    (
      'an AnimatedSwitcher',
      const AnimatedSwitcher(
        duration: Duration(milliseconds: 100),
        child: _glass,
      ),
    ),
  ]) {
    testWidgets('Glass under $name is caught', (tester) async {
      expect(await _found(tester, faded), isNotEmpty);
    });
  }

  testWidgets('Glass that fades by its own strength passes', (tester) async {
    expect(await _found(tester, const FadedGlass(.5, child: _glass)), isEmpty);
  });

  testWidgets('Glass that fades with its own ground passes', (tester) async {
    expect(
      await _found(
        tester,
        const Opacity(
          opacity: .5,
          child: ColoredBox(color: Colors.white, child: _glass),
        ),
      ),
      isEmpty,
    );
  });

  testWidgets('Words that stay while the glass fades are caught', (
    tester,
  ) async {
    const words = Text('Words', textDirection: TextDirection.ltr);
    expect(
      await _found(tester, const FadedGlass(.5, child: words)),
      isNotEmpty,
    );
    expect(
      await _found(tester, const FadedGlass(.5, child: BesideGlass(words))),
      isEmpty,
    );
  });
}
