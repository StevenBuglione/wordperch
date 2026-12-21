import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/collection_chrome.dart';
import 'package:wordperch_playground/reader/components.dart' show showPage;
import 'package:wordperch_playground/reader/cover_grid.dart';
import 'package:wordperch_playground/reader/mini_player.dart';
import 'package:wordperch_playground/reader/phone_bar.dart';
import 'package:wordperch_playground/reader/phone_collection.dart';
import 'package:wordperch_playground/reader/resume_strip.dart';
import 'package:wordperch_playground/reader/shelves.dart';

import 'library_test.dart' show click;
import 'phone_playback_path_test.dart' show loadPhoneFonts, openPhone;
import 'review_test.dart' show button;

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(loadPhoneFonts);
  testWidgets('Each book shelf remembers only its own horizontal offset', (
    t,
  ) async {
    await openPhone(t);
    final first = t.widget<BookShelf>(find.byType(BookShelf).first);
    final books = [...first.row.books, ...first.row.books, ...first.row.books];
    final vertical = ScrollController();
    addTearDown(vertical.dispose);
    final bucket = PageStorageBucket();
    Widget shelves() => MaterialApp(
      home: Scaffold(
        body: PageStorage(
          bucket: bucket,
          child: ListView(
            key: const PageStorageKey('discovery'),
            controller: vertical,
            children: [
              for (var i = 0; i < 6; i++)
                BookShelf(
                  first.session,
                  (
                    title: 'Shelf $i',
                    builtIn: null,
                    books: books,
                    reason: null,
                  ),
                  first.open,
                  key: ValueKey(i),
                ),
            ],
          ),
        ),
      ),
    );
    await t.pumpWidget(shelves());
    await t.pumpAndSettle();
    ScrollPosition position(int i) => t
        .state<ScrollableState>(
          find
              .descendant(
                of: find.byKey(ValueKey(i)),
                matching: find.byType(Scrollable),
              )
              .first,
        )
        .position;
    expect(position(0).maxScrollExtent, greaterThan(100));
    position(0).jumpTo(95);
    await t.pumpAndSettle();
    vertical.jumpTo(vertical.position.maxScrollExtent);
    await t.pumpAndSettle();
    expect(find.byKey(const ValueKey(0)), findsNothing);
    expect(position(5).pixels, 0);
    position(5).jumpTo(55);
    await t.pumpAndSettle();
    vertical.jumpTo(0);
    await t.pumpAndSettle();
    expect(position(0).pixels, 95);
    expect(position(1).pixels, 0);
    await t.pumpWidget(const SizedBox.shrink());
  });
  testWidgets(
    'Continue Reading keeps the same listening session and lets you change tabs',
    (t) async {
      await openPhone(t);
      await click(t, 'Listen');
      await click(t, 'Minimize');
      final mini = find.byType(MiniPlayer);
      final player = t.widget<MiniPlayer>(mini).item.player;
      await click(t, 'Continue Reading, See all');
      expect(t.widget<MiniPlayer>(mini).item.player, same(player));
      expect(button('Library').hitTestable(), findsOneWidget);
      await click(t, 'Library');
      expect(t.widget<MiniPlayer>(mini).item.player, same(player));
      await t.pumpWidget(const SizedBox.shrink());
    },
  );
  testWidgets('Standalone author books keep the shared dock on See all', (
    t,
  ) async {
    await openPhone(t);
    final row = find.byType(BookShelf).first;
    final first = t.widget<BookShelf>(row);
    final context = t.element(row);
    final books = [
      for (int i = 0; i < 5; i++)
        CatalogBook.fromJson({
          'title': 'Standalone $i',
          'id': 'other$i',
          'library': 'Studio',
        }),
    ];
    final back = showPage<void>(
      context,
      CollectionDock.browse(
        context,
        Scaffold(
          body: SafeArea(
            child: CustomScrollView(
              slivers: [
                AuthorShelves(first.session, books, first.open, (_) {}),
              ],
            ),
          ),
        ),
      ),
    );
    await t.pumpAndSettle();
    await click(t, 'Books, See all');
    expect(find.byType(CoverGrid), findsOneWidget);
    expect(button('Home').hitTestable(), findsOneWidget);
    expect(find.byType(ResumeStrip).hitTestable(), findsOneWidget);
    await click(t, 'Library');
    await back;
    await t.pumpWidget(const SizedBox.shrink());
  });
  for (final d in [Display.phone, Display.small, Display.landscape]) {
    testWidgets(
      'Now Reading stays with tabs on Details and Library directories on ${d.name}',
      (t) async {
        await openPhone(t);
        t.view.physicalSize = Size(d.w, d.h);
        t.view.padding = FakeViewPadding(
          top: d.top,
          bottom: d.bottom,
          left: d.side,
          right: d.side,
        );
        await t.pumpAndSettle();
        final strip = find.byType(ResumeStrip);
        final id = t.widget<ResumeStrip>(strip).spot.book.id;
        void check() {
          expect(find.byType(PhoneBar), findsOneWidget);
          expect(button('Home').hitTestable(), findsOneWidget);
          expect(t.widget<ResumeStrip>(strip).spot.book.id, id);
          expect(strip.hitTestable(), findsOneWidget);
        }

        for (final label in [
          'Details',
          'Library',
          'Authors',
          'Back',
          'Series',
          'Back',
          'Search',
          'Ask',
          'Notebook',
        ]) {
          await click(t, label);
          check();
        }
        await t.pumpWidget(const SizedBox.shrink());
      },
    );
  }
}
