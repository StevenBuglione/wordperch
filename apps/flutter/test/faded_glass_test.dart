import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/faded_glass.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';

import 'support/faded_glass.dart';

const _glass = GlassSurface(child: SizedBox.square(dimension: 44));

const _lifted = DecoratedBox(
  decoration: BoxDecoration(
    color: Colors.white,
    borderRadius: BorderRadius.all(Radius.circular(8)),
    boxShadow: [BoxShadow(blurRadius: 22, color: Colors.black45)],
  ),
);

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

  testWidgets('Glass is judged where a portal paints it', (tester) async {
    Widget fading(Widget child) =>
        FadeTransition(opacity: const AlwaysStoppedAnimation(.5), child: child);
    Widget opened({required Widget here, required Widget there}) =>
        OverlayPortal(
          key: UniqueKey(),
          controller: OverlayPortalController()..show(),
          overlayChildBuilder: (_) => Center(child: there),
          child: here,
        );
    const nothing = SizedBox();
    expect(
      await _found(tester, fading(opened(here: nothing, there: _glass))),
      isEmpty,
    );
    expect(
      await _found(tester, fading(opened(here: _glass, there: nothing))),
      isNotEmpty,
    );
    expect(
      await _found(tester, opened(here: nothing, there: fading(_glass))),
      isNotEmpty,
    );
  });

  testWidgets('A shadow under a fade is caught', (tester) async {
    for (final faded in [
      const Opacity(opacity: .5, child: _lifted),
      const FadeTransition(opacity: AlwaysStoppedAnimation(.5), child: _lifted),
    ]) {
      expect(await _found(tester, faded), isNotEmpty);
    }
    expect(await _found(tester, _lifted), isEmpty);
  });

  testWidgets('A shadow that leaves with its box in a switch passes', (
    tester,
  ) async {
    const time = Duration(milliseconds: 100);
    const empty = SizedBox();
    await _found(
      tester,
      const AnimatedSwitcher(duration: time, child: _lifted),
    );
    await _found(tester, const AnimatedSwitcher(duration: time, child: empty));
    await tester.pump(const Duration(milliseconds: 50));
    expect(fadedGlass(tester), isEmpty);
  });

  testWidgets('A square layer that dims a rounded box is caught', (
    tester,
  ) async {
    const dim = ColoredBox(color: Color(0x59000000));
    Widget over(Widget lid) => Center(
      child: SizedBox(
        width: 100,
        height: 159,
        child: Stack(
          children: [
            const SizedBox(width: 100, height: 150, child: _lifted),
            Positioned.fill(child: lid),
          ],
        ),
      ),
    );
    expect(await _found(tester, over(dim)), isNotEmpty);
    expect(
      await _found(
        tester,
        ClipRRect(borderRadius: BorderRadius.circular(40), child: over(dim)),
      ),
      isNotEmpty,
    );
    expect(
      await _found(
        tester,
        over(ClipRRect(borderRadius: BorderRadius.circular(8), child: dim)),
      ),
      isEmpty,
    );
  });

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
