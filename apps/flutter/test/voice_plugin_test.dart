import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'support/phone_tour.dart';
import 'support/steady_binding.dart';

final _pictures = Platform.environment['PAGE_PICTURES'];

Future<void> _show(PhoneTour tour, String words) async {
  await tour.tester.scrollUntilVisible(
    find.text(words),
    200,
    scrollable: find.byType(Scrollable).last,
  );
  await tour.settle();
}

void main() {
  SteadyTestBinding.ensureInitialized();
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a voice service is connected and turned on from its own page', (
    tester,
  ) async {
    await PhoneTour.run(tester, (tour) async {
      await tour.visit(['admin', 'plugins']);
      await _show(tour, 'Your own voice service');
      await tour.tap('Your own voice service');
      if (find.text('Install').evaluate().isNotEmpty) {
        await tour.tap('Install');
      }
      if (_pictures case final folder?) {
        await tour.loadPictures();
        await tour.photograph('$folder/plugin-on.png');
      }
      await tour.tap('Connect a live voice service');
      if (_pictures case final folder?) {
        await tour.photograph('$folder/plugin-service.png');
      }
      expect(find.text('No live voice service is connected.'), findsOneWidget);
      await tour.tester.tap(find.bySemanticsLabel('Back').last);
      await tour.settle();

      await _show(tour, 'Turn off');
      await tour.tap('Turn off');
      await tour.tester.tap(find.text('Turn off').last);
      await tour.settle();
      expect(find.text('This plugin is turned off.'), findsOneWidget);
      expect(find.text('Connect a live voice service'), findsNothing);
      expect(find.text('Turn on'), findsNWidgets(2));
      await tour.tester.drag(
        find.byType(Scrollable).last,
        const Offset(0, 2000),
      );
      await tour.settle();
      if (_pictures case final folder?) {
        await tour.photograph('$folder/plugin-off.png');
      }
      await tour.tester.tap(find.text('Turn on').first);
      await tour.settle();
      expect(find.text('This plugin is turned off.'), findsNothing);
      expect(find.text('Connect a live voice service'), findsOneWidget);
    }, screen: const Size(402, 874));
  });
}
