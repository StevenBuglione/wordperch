import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/domain/note_facts.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/note_list.dart';
import 'package:wordperch_playground/reader/phone_bar.dart';
import 'package:wordperch_playground/ui/cover_light.dart';
import 'package:wordperch_playground/ui/press.dart';
import 'package:wordperch_playground/ui/tones.dart';

import 'library_test.dart' show click;
import 'note_proposal_test.dart' show storm, lamp;
import 'reader_language_test.dart' show stored;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

Future<void> openNotebook(WidgetTester t, Display d) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = Size(d.w, d.h);
  t.view.padding = FakeViewPadding(
    top: d.top,
    bottom: d.bottom,
    left: d.side,
    right: d.side,
  );
  addTearDown(t.view.reset);
  final style = await stored({'welcomed': '1'});
  addTearDown(style.dispose);
  await t.pumpWidget(
    ReaderApplication(
      fixture(
        entries: [
          {
            ...storm,
            'createdAt': 100,
            'body': 'The warning\n\nWhy did the lamp go dark?\n\n#signal',
          },
          {...lamp, 'createdAt': 80},
          {...lamp, 'createdAt': 60, 'id': 'c', 'title': 'Old note'}
            ..remove('revision'),
        ],
      ),
      style: style,
    ),
  );
  await t.pumpAndSettle();
  await click(t, 'Notebook');
}

void main() {
  testWidgets(
    'The first frame back uses the last visible jacket only for the same reader and book',
    (t) async {
      final data = await rootBundle.load('assets/library-review.jpg');
      int loads = 0;
      LibrarySession session(String reader) {
        final api = fixture(
          intercept: (request) async {
            if (reader != 'a' || !request.url.path.endsWith('/one/cover')) {
              return null;
            }
            loads++;
            return http.Response.bytes(
              data.buffer.asUint8List(data.offsetInBytes, data.lengthInBytes),
              200,
              headers: {'content-type': 'image/jpeg'},
            );
          },
        );
        final s = LibrarySession(
          Access(api, browser: false),
          ReaderIdentity.fromJson({
            'id': reader,
            'name': reader,
            'role': 'reader',
          }),
        );
        addTearDown(api.close);
        addTearDown(s.dispose);
        return s;
      }

      final current = session('a'), other = session('b');
      Widget frame(LibrarySession s, String book) => MaterialApp(
        home: Center(
          child: NoteCover(s, NoteFacts({...storm, 'bookId': book}), 50),
        ),
      );
      await t.pumpWidget(frame(current, 'one'));
      await t.pumpAndSettle();
      final image = t.widget<Image>(find.byType(Image)).image;
      await t.runAsync(() async {
        await precacheImage(image, t.element(find.byType(NoteCover)));
      });
      await t.pumpAndSettle();
      expect(current.lastCover('one'), image);
      final book = CatalogBook.fromJson({
        'id': 'one',
        'title': 'One',
        'library': 'Shelf',
      });
      await t.pumpWidget(
        MaterialApp(
          home: ToneScope(
            Tones.phoneDark,
            child: Center(
              child: SizedBox(
                width: 280,
                height: 480,
                child: BookLight(
                  current,
                  book,
                  const SizedBox.shrink(),
                  dim: .08,
                ),
              ),
            ),
          ),
        ),
      );
      final light = t.widget<CoverLight>(find.byType(CoverLight));
      expect(light.spotlight, isTrue);
      expect(light.image, same(image));
      expect(t.widget<RawImage>(find.byType(RawImage)).image, isNotNull);
      await t.pumpWidget(const SizedBox.shrink());
      await t.pumpWidget(frame(current, 'one'));
      expect(t.widget<Image>(find.byType(Image)).image, image);
      expect(t.widget<RawImage>(find.byType(RawImage)).image, isNotNull);
      expect(loads, 1);
      await t.pumpWidget(frame(current, 'two'));
      expect(find.byType(Image), findsNothing);
      await t.pumpWidget(frame(current, 'one'));
      expect(find.byType(Image), findsOneWidget);
      await t.pumpWidget(frame(other, 'one'));
      expect(find.byType(Image), findsNothing);
      await t.pumpAndSettle();
      expect(find.text('The Keeper'), findsOneWidget);
    },
  );

  const first = 'Chapter 2 The Keeper';
  const tools = 'Notebook tools';
  const search = 'Search notes, books or #tags';
  for (final d in [Display.phone, Display.small, Display.landscape]) {
    testWidgets(
      '${d.name} return from a filtered tag and keep the note intact',
      (t) async {
        await openNotebook(t, d);
        await click(t, first);
        final words = t
            .widgetList<SelectableText>(find.byType(SelectableText))
            .map((text) => text.data);
        expect(
          words,
          containsAll(['The warning', 'Why did the lamp go dark?']),
        );
        expect(button('Ask this question'), findsOneWidget);
        await click(t, '#signal');
        expect(
          t.widget<TextField>(find.byType(TextField)).controller!.text,
          '#signal',
        );
        expect(button('Chapter 10 The Keeper'), findsNothing);
        final field = t.getRect(find.byType(TextField));
        expect(field.contains(t.getCenter(button('Clear search'))), isTrue);
        expect(field.contains(t.getCenter(button('Cancel'))), isFalse);
        await click(t, 'Clear search');
        expect(button('Cancel'), findsOneWidget);
        expect(
          t.widget<TextField>(find.byType(TextField)).controller!.text,
          isEmpty,
        );
        await click(t, 'Cancel');
        expect(find.text('Recent Notes'), findsOneWidget);
        expect(button('Chapter 10 The Keeper'), findsOneWidget);
        await t.pumpWidget(const SizedBox.shrink());
      },
    );
    testWidgets(
      '${d.name} drag to practice, cancel and reveal without leaving the note',
      (t) async {
        await openNotebook(t, d);
        await click(t, first);
        final start = t.getCenter(button('Note'));
        final end = t.getCenter(button('Practice'));
        final touch = await t.startGesture(start);
        await touch.moveTo(end);
        await t.pump();
        await touch.cancel();
        await t.pumpAndSettle();
        expect(button('Read passage'), findsOneWidget);
        expect(button('Reveal answer'), findsNothing);
        await t.dragFrom(start, end - start);
        await t.pumpAndSettle();
        final prompt = find.text('The warning');
        final position = t.getTopLeft(prompt);
        await click(t, 'Reveal answer');
        expect(t.getTopLeft(prompt), position);
        await click(t, 'Try again');
        await click(t, 'Note');
        expect(button('Read passage'), findsOneWidget);
        await t.pumpWidget(const SizedBox.shrink());
      },
    );
    testWidgets(
      '${d.name} large type keeps the passage and practice action reachable',
      (t) async {
        t.platformDispatcher.textScaleFactorTestValue = 2;
        addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
        await openNotebook(t, d);
        await click(t, first);
        await t.ensureVisible(button('Read passage'));
        await t.pumpAndSettle();
        expect(button('Read passage').hitTestable(), findsOneWidget);
        await click(t, 'Practice');
        await click(t, 'Reveal answer');
        await click(t, 'Try again');
        await click(t, 'Note');
        await click(t, 'Back to notes');
        expect(find.text('Recent Notes'), findsOneWidget);
        await t.pumpWidget(const SizedBox.shrink());
      },
    );
    testWidgets('${d.name} last note clears the floating bar', (t) async {
      await openNotebook(t, d);
      final list = find.descendant(
        of: find.byType(NoteList),
        matching: find.byType(ListView),
      );
      expect(t.getBottomLeft(list).dy, d.h);
      await t.drag(list, const Offset(0, -580));
      await t.pumpAndSettle();
      expect(
        t.getBottomLeft(button('Old note The Keeper')).dy,
        lessThan(t.getTopLeft(find.byType(PhoneBar)).dy),
      );
      await t.pumpWidget(const SizedBox.shrink());
    });
    testWidgets(
      '${d.name} long press selects a note in place and back restores the list',
      (t) async {
        await openNotebook(t, d);
        final row = button(first);
        final origin = t.getRect(row);
        expect(
          t.getSize(button('Highlights')).shortestSide,
          greaterThanOrEqualTo(44),
        );
        expect(
          t.getSize(button('New note')).shortestSide,
          greaterThanOrEqualTo(44),
        );
        final old = find.byWidgetPredicate(
          (w) => w is Press && w.name == 'Old note The Keeper',
        );
        if (d == Display.phone) {
          expect(t.widget<Press>(old).onLongPress, isNull);
        }
        await t.longPress(row);
        await t.pumpAndSettle();
        expect(t.getRect(row), origin);
        expect(button('Suggest for 1'), findsOneWidget);
        expect(button('Edit note'), findsNothing);
        final end = t.getRect(button('Stop selecting'));
        await click(t, first);
        expect(t.getRect(button('Stop selecting')), end);
        expect(button('Suggest for 1'), findsNothing);
        await t.binding.handlePopRoute();
        await t.pumpAndSettle();
        expect(t.getRect(row), origin);
        expect(find.text('Recent Notes'), findsOneWidget);
        await t.pumpWidget(const SizedBox.shrink());
      },
    );
    testWidgets(
      '${d.name} cancel search and back restore recent notes without leaving Notebook',
      (t) async {
        await openNotebook(t, d);
        for (final system in [false, true]) {
          await click(t, search);
          final field = find.byType(TextField);
          await t.enterText(field, 'no lamp in this phrase');
          await t.pumpAndSettle();
          expect(button(first), findsNothing);
          if (system) {
            await t.binding.handlePopRoute();
            await t.pumpAndSettle();
          } else {
            await click(t, 'Cancel');
          }
          expect(find.text('Recent Notes'), findsOneWidget);
          expect(button(first), findsOneWidget);
        }
        await t.pumpWidget(const SizedBox.shrink());
      },
    );
  }
  testWidgets(
    'phone tools can be dismissed before opening and compact changes recent rows',
    (t) async {
      await openNotebook(t, Display.phone);
      final full = t.getSize(find.byType(NoteCover).first);
      await t.tap(button(tools));
      await t.pump();
      await t.pump(const Duration(milliseconds: 65));
      await t.tapAt(const Offset(20, 350));
      await t.pumpAndSettle();
      expect(button('Select notes'), findsNothing);
      await click(t, tools);
      await click(t, 'Display');
      await click(t, 'Compact');
      expect(
        t.getSize(find.byType(NoteCover).first).height,
        lessThan(full.height),
      );
      await t.pumpWidget(const SizedBox.shrink());
    },
  );
  testWidgets('large text tools remain reachable with motion disabled', (
    t,
  ) async {
    t.platformDispatcher.textScaleFactorTestValue = 2;
    t.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
    addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
    await openNotebook(t, Display.small);
    await t.tap(button(tools));
    await t.pump();
    await t.pump();
    expect(button('Select notes').hitTestable(), findsOneWidget);
    await click(t, 'Display');
    await click(t, 'Compact');
    await t.pumpWidget(const SizedBox.shrink());
  });
}
