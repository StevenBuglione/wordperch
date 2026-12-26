import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/settings_map.dart';
import 'package:wordperch_playground/reader/archive_actions.dart';
import 'package:wordperch_playground/reader/couch/settings.dart';
import 'package:wordperch_playground/reader/navigation.dart';

import 'support/couch.dart';
import 'support/phone_tour.dart';

const _export = 'Export your data', _import = 'Import a WordPerch export';

Finder _files() => find.byWidgetPredicate(
  (widget) => widget is ArchiveActions && widget.includeFiles,
  skipOffstage: false,
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (name, window) in const [
    ('a phone', Size(402, 874)),
    ('an iPad', Size(1194, 834)),
    ('a computer', Size(1440, 900)),
  ]) {
    testWidgets('$name shows export and import on one page of Settings', (
      tester,
    ) async {
      final pages = <String>[];
      final firsts = {
        for (final MapEntry(:key, :value)
            in settingsLinks.entries.toList().reversed)
          value: key,
      };
      for (final link in {'', ...firsts.values, ...dataLinks}) {
        await PhoneTour.run(tester, screen: window, (tour) async {
          await tour.visit(['settings', if (link.isNotEmpty) link]);
          await tour.settle(20);
          final found = _files().evaluate().length;
          expect(found, lessThan(2), reason: link);
          if (found == 0) return;
          pages.add(link);
          expect(find.text(_export, skipOffstage: false), findsOneWidget);
          expect(find.text(_import, skipOffstage: false), findsOneWidget);
        });
      }
      expect(pages.toSet().difference(dataLinks), isEmpty);
      expect(pages, isNotEmpty);
    });
  }

  testWidgets('a TV offers neither, also when a link opens its settings', (
    tester,
  ) async {
    await Couch.app(tester, (couch) async {
      final page = tester.element(find.byType(Scaffold).first);
      ReaderNavigation.of(
        page,
      )!.visit!(const ReaderLocation(['settings'])).ignore();
      await couch.settle();
      expect(find.byType(CouchSettings), findsOneWidget);
      expect(find.byType(ArchiveActions), findsNothing);
      expect(find.text(_export), findsNothing);
    });
  });
}
