import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/notes/proposal/card.dart';

import 'display_window.dart';
import 'library_test.dart' show click;
import 'note_proposal_test.dart' show storm, lamp;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

void main() {
  for (final d in Display.values) {
    testWidgets(
      'Local changes preview, select, inspect as text and reject on ${d.name}',
      (t) async {
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = Size(d.w, d.h);
        addTearDown(t.view.reset);
        final requests = <String>[];
        await t.pumpWidget(
          presetWindow(
            d,
            ReaderApplication(
              fixture(
                tv: d.couch,
                entries: [storm, lamp],
                intercept: (r) async {
                  if (r.method != 'GET') requests.add(r.url.path);
                  return null;
                },
              ),
            ),
          ),
        );
        await t.pumpAndSettle();
        await click(t, 'Notebook');
        requests.clear();
        if (d.couch) {
          expect(button('Select notes'), findsNothing);
          expect(button('Edit note'), findsNothing);
          return;
        }
        if (d.readerChrome) await click(t, 'Notebook tools');
        await click(t, 'Select notes');
        await click(t, 'Chapter 2 The Keeper');
        await click(t, 'Chapter 10 The Keeper');
        await click(t, 'Suggest for 2');
        expect(find.byType(ChangeCard), findsNothing);
        await click(t, 'Suggest changes');
        expect(find.byType(ChangeCard), findsNWidgets(3));
        expect(find.text('Apply 0 changes'), findsOneWidget);
        await click(t, 'Show as text');
        expect(find.byType(ChangeCard), findsNothing);
        expect(find.byType(SelectableText), findsOneWidget);
        await click(t, 'Show changes');
        await t.ensureVisible(find.byType(SwitchListTile).first);
        await t.pumpAndSettle();
        await t.tap(find.byType(SwitchListTile).first);
        await t.pumpAndSettle();
        expect(button('Apply 1 change'), findsOneWidget);
        await click(t, 'Reject');
        expect(requests, isEmpty);
        if (d.readerChrome) await click(t, 'Notebook tools');
        expect(button('Select notes'), findsOneWidget);
        await t.pumpWidget(const SizedBox());
      },
    );
  }
}
