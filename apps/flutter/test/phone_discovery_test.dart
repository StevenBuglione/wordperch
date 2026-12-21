import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api/models.g.dart' as wire;
import 'package:wordperch_playground/data/browse.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/book_scroll_edge.dart';
import 'package:wordperch_playground/reader/cover_stage.dart';
import 'package:wordperch_playground/reader/library_notice.dart';
import 'package:wordperch_playground/reader/phone_collection.dart';
import 'package:wordperch_playground/reader/search/result_tiles.dart';
import 'package:wordperch_playground/reader/search/results_model.dart';
import 'package:wordperch_playground/studio/fixture.dart';
import 'package:wordperch_playground/studio/library.dart';

import 'library_test.dart' show click;
import 'phone_playback_path_test.dart' show loadPhoneFonts, openPhone;
import 'reader_search_test.dart' show enter, scope, search;
import 'review_test.dart' show button;

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(loadPhoneFonts);

  testWidgets(
    'Book information passes the portrait dock through both collection links',
    (t) async {
      await openPhone(t);
      await click(t, 'Details');
      await click(t, 'Details');
      await click(t, 'Mae Linden');
      expect(button('Home').hitTestable(), findsOneWidget);
      await click(t, 'Back');
      await click(t, '2 of 2 in The Harbour novels');
      expect(button('Search').hitTestable(), findsOneWidget);
      await click(t, 'Home');
      expect(button('Continue reading').hitTestable(), findsOneWidget);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets(
    'A 65-book author can be filtered and cleared without leaving the catalogue',
    (t) async {
      final api = fixture();
      addTearDown(api.close);
      await search(t, Display.phone, api);
      await enter(t, 'Arden Vale');
      await click(t, 'Arden Vale');
      expect(find.byType(AuthorShelves), findsOneWidget);
      await enter(t, 'Volume 65');
      expect(button('Volume 65'), findsOneWidget);
      expect(button('Volume 1'), findsNothing);
      await enter(t, '');
      expect(button('The Lantern Cycle, See all'), findsOneWidget);
      await click(t, 'Back');
      expect(
        t.widget<TextField>(find.byType(TextField)).controller!.text,
        'Arden Vale',
      );
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets(
    'A long author shelf keeps search within reach and restores the filtered selection',
    (t) async {
      final library = StudioLibrary('catalogue');
      final api = fixture(
        strict: false,
        intercept: (request) async {
          final path = request.url.path;
          if (path.endsWith('/cover') || path.contains('/covers/')) return null;
          return library.handle(request);
        },
      );
      addTearDown(api.close);
      await search(t, Display.phone, api);
      await enter(t, 'Mae');
      await click(t, 'Mae Linden');
      final width = t.getSize(button('The Last Light')).width;
      await t.dragFrom(const Offset(205, 720), const Offset(0, -537));
      await t.pumpAndSettle();
      await click(t, 'Find a title');
      expect(t.testTextInput.isVisible, isTrue);
      await enter(t, 'North Line');
      expect(button('The Last Light'), findsNothing);
      expect(t.getSize(button('Signal Fire')).width, width);
      await click(t, 'The North Line, See all');
      await click(t, 'Signal Fire, Reading now · 46% read');
      expect(button('Chapter 1'), findsOneWidget);
      final book = find.byWidgetPredicate(
        (w) => w is BookCover && w.book.title == 'Signal Fire' && !w.lifted,
      );
      expect(t.getCenter(book.last).dx, closeTo(Display.phone.w / 2, 1));
      await click(t, 'Back');
      await click(t, 'Back');
      expect(
        t.widget<TextField>(find.byType(TextField)).controller!.text,
        'North Line',
      );
      expect(t.testTextInput.isVisible, isFalse);
      await click(t, 'Clear search');
      expect(button('The Last Light'), findsOneWidget);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets(
    'Two unfinished volumes keep the same active book on Author and Series',
    (t) async {
      await openPhone(t);
      await click(t, 'Details');
      await click(t, 'By Mae Linden');
      const current = 'The River Gate, Reading now · 24% read';
      expect(button(current).hitTestable(), findsOneWidget);
      expect(find.byType(AuthorShelves), findsOneWidget);
      await click(t, 'The Harbour novels, See all');
      expect(button(current).hitTestable(), findsOneWidget);
      expect(
        button('Details for The River Gate').hitTestable(),
        findsOneWidget,
      );
      final drag = await t.startGesture(const Offset(2, 350));
      await drag.moveBy(const Offset(32, 0));
      await t.pump();
      await drag.moveBy(const Offset(80, 0));
      await t.pump();
      expect(
        t.getTopLeft(find.byType(PhoneCollectionHeading).last).dx,
        greaterThan(40),
      );
      await drag.moveBy(const Offset(-64, 0));
      await t.pump();
      await drag.up();
      await t.pumpAndSettle();
      expect(
        button('Details for The River Gate').hitTestable(),
        findsOneWidget,
      );
      await t.flingFrom(const Offset(1, 380), const Offset(360, 0), 1000);
      await t.pumpAndSettle();
      expect(find.byType(AuthorShelves), findsOneWidget);
      await click(t, current);
      expect(button('Chapter 1'), findsOneWidget);
      await click(t, 'Back');
      expect(button(current).hitTestable(), findsOneWidget);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets(
    'A different next book stays visible alongside the current volume',
    (t) async {
      final library = StudioLibrary('missing');
      library.books.first.addAll({'status': 'unread', 'progressPercent': 0});
      final api = library.open(tv: false);
      addTearDown(api.close);
      await search(t, Display.phone, api);
      await enter(t, 'Mae');
      await click(t, 'Mae Linden');
      await click(t, 'The Harbour novels, See all');
      expect(button('The Last Light, Reading now · 37% read'), findsOneWidget);
      expect(button('The River Gate Book 2  ·  Up next'), findsOneWidget);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets(
    'Tapping either series row returns to that jacket above the dock',
    (t) async {
      await openPhone(t);
      await click(t, 'Details');
      await click(t, 'By Mae Linden');
      await click(t, 'The Harbour novels, See all');
      final edge = find.byType(BookScrollEdge);
      expect(t.widget<BookScrollEdge>(edge).inset, Display.phone.top);
      for (final title in [
        'The Last Light Book 1  ·  37% read',
        'The River Gate Book 2  ·  24% read',
      ]) {
        final row = button(title);
        final bounds = t.getRect(row);
        expect(bounds.bottom, lessThan(t.getTopLeft(button('Search')).dy));
        await click(t, title);
        expect(button('Chapter 1'), findsOneWidget);
        expect(t.widget<BookScrollEdge>(edge).inset, Display.phone.top);
        await click(t, 'Back');
        expect(t.getRect(row), bounds);
        expect(
          find.descendant(of: row, matching: find.byType(Hero)),
          findsOneWidget,
        );
      }
      await click(t, 'Details for The River Gate');
      expect(button('Chapter 1'), findsOneWidget);
      await click(t, 'Back');
      expect(
        find.descendant(
          of: find.byType(PhoneCollectionHeading),
          matching: find.byType(Hero),
        ),
        findsOneWidget,
      );
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets('Home actions travel with the title even on a quick reversal', (
    t,
  ) async {
    await openPhone(t);
    final heading = find.byType(PhoneHomeTitle);
    final account = button('Account');
    final position = Scrollable.of(t.element(heading)).position;
    final center = t.getCenter(account);
    final relative = center - t.getCenter(heading);
    for (final offset in [18.0, 39.0, 12.0, 0.0]) {
      position.jumpTo(offset);
      await t.pump();
      expect(t.getCenter(account) - t.getCenter(heading), relative);
    }
    position.jumpTo(100);
    await t.pump();
    expect(account.hitTestable(), findsNothing);
    position.jumpTo(0);
    await t.pump();
    expect(account.hitTestable(), findsOneWidget);
    expect(t.getCenter(account), center);
    await t.pumpWidget(const SizedBox.shrink());
  });

  testWidgets(
    'The compact heading follows the last line and clears both tools',
    (t) async {
      await openPhone(t);
      t.platformDispatcher.textScaleFactorTestValue = 2;
      addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
      await t.pumpAndSettle();
      await click(t, 'Details');
      final toolbar = find.byType(BookScrollEdge);
      final edge = t.widget<BookScrollEdge>(toolbar);
      final title = find.byType(PhoneCoverTitle).last;
      final label = find.descendant(
        of: toolbar,
        matching: find.text('The River Gate'),
      );
      final opacity = find
          .ancestor(of: label, matching: find.byType(Opacity))
          .first;
      final start = t.getBottomLeft(title).dy - edge.inset - kToolbarHeight;
      for (final step in [0.0, 16.0, 32.0, 16.0, 0.0]) {
        edge.scroll.jumpTo(start + step);
        await t.pump();
        expect(t.widget<Opacity>(opacity).opacity, closeTo(step / 32, .01));
        final bounds = t.getRect(label);
        expect(bounds.left, greaterThan(t.getRect(button('Back')).right + 8));
        expect(bounds.right, lessThan(t.getRect(button('Details')).left - 8));
      }
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets('The compact book title shields actions scrolled behind it', (
    t,
  ) async {
    await openPhone(t);
    await click(t, 'Details');
    final edge = t.widget<BookScrollEdge>(find.byType(BookScrollEdge));
    final resume = button('Resume');
    final title = Offset(
      t.getCenter(resume).dx,
      edge.inset + kToolbarHeight / 2,
    );
    edge.scroll.jumpTo(t.getCenter(resume).dy - title.dy);
    await t.pumpAndSettle();
    expect(t.getRect(resume).contains(title), isTrue);
    expect(resume.hitTestable(), findsNothing);
    await t.tapAt(title);
    await t.pumpAndSettle();
    expect(button('Chapter 1').hitTestable(), findsOneWidget);
    await click(t, 'Back');
    expect(button('Details').hitTestable(), findsOneWidget);
    await t.pumpWidget(const SizedBox.shrink());
  });

  testWidgets(
    'Search releases its title, keeps the field pinned and returns above the dock',
    (t) async {
      await openPhone(t);
      await click(t, 'Search');
      final field = find.byType(TextField);
      final resting = t.getRect(field);
      final focus = t.widget<TextField>(field).focusNode!;
      Future<void> scroll(double dy) async {
        await t.dragFrom(const Offset(177, 421), Offset(0, dy));
        await t.pumpAndSettle();
      }

      await scroll(-163);
      final pinned = t.getRect(field);
      expect(pinned.top, closeTo(Display.phone.top + 8, 1));
      expect(pinned.top, lessThan(resting.top));
      await scroll(-520);
      expect(t.getRect(field), pinned);
      expect(field.hitTestable(), findsOneWidget);
      final last = button('Ask about this book');
      expect(last.hitTestable(), findsOneWidget);
      expect(
        t.getBottomRight(last).dy,
        lessThan(t.getTopLeft(button('Search')).dy),
      );
      await scroll(740);
      expect(t.getRect(field), resting);
      await scroll(-310);
      await t.tap(field);
      t.view.viewInsets = const FakeViewPadding(bottom: 320);
      await t.pumpAndSettle();
      expect(t.widget<TextField>(field).focusNode, same(focus));
      expect(focus.hasFocus, isTrue);
      await enter(t, 'Mae');
      expect(t.getRect(field).top, pinned.top);
      expect(button('Mae Linden').hitTestable(), findsOneWidget);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets(
    'The last search action clears a restored player and the bottom inset',
    (t) async {
      await openPhone(t);
      for (final label in ['Details', 'Listen', 'Minimize', 'Search']) {
        await click(t, label);
      }
      final last = button('Ask about this book');
      await t.dragFrom(const Offset(178, 565), const Offset(0, -435));
      await t.pumpAndSettle();
      await t.timedDragFrom(
        const Offset(176, 320),
        const Offset(0, 42),
        const Duration(milliseconds: 600),
      );
      await t.pumpAndSettle();
      expect(button('Continue listening').hitTestable(), findsOneWidget);
      expect(last.hitTestable(), findsOneWidget);
      expect(
        t.getBottomRight(last).dy,
        lessThan(t.getTopLeft(button('Continue listening')).dy),
      );
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets(
    'Author search leads to one featured match with the two books still available',
    (t) async {
      await openPhone(t);
      await click(t, 'Search');
      await enter(t, 'Mae');
      expect(t.widget<GroupMatch>(find.byType(GroupMatch)).featured, isTrue);
      final author = button('Mae Linden');
      final book = button('The River Gate');
      expect(t.getTopLeft(author).dy, lessThan(t.getTopLeft(book).dy));
      await click(t, 'Mae Linden');
      expect(find.byType(AuthorShelves), findsOneWidget);
      await click(t, 'Back');
      expect(
        t.widget<TextField>(find.byType(TextField)).controller!.text,
        'Mae',
      );
      await scope(t, 'Books  2');
      expect(find.byType(GroupMatch), findsNothing);
      expect(book, findsOneWidget);
      expect(button('The Last Light'), findsOneWidget);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets(
    'Portrait keeps the query and selected scope across nested shelves and a book',
    (t) async {
      await openPhone(t);
      await click(t, 'Search');
      final field = find.byType(TextField);
      final resting = t.getRect(field);
      await enter(t, 'Mae');
      final editing = t.getRect(field);
      expect(editing.left, resting.left);
      expect(editing.height, closeTo(resting.height, 1));
      expect(t.getCenter(button('Back')).dx, greaterThan(editing.right));
      final match = t.widget<GroupMatch>(find.byType(GroupMatch));
      expect(match.jackets.map((b) => b.id).toSet(), hasLength(2));
      await scope(t, 'Authors  1');
      expect(button('The River Gate'), findsNothing);
      await click(t, 'Mae Linden');
      await click(t, 'The Harbour novels, See all');
      expect(button('Search').hitTestable(), findsOneWidget);
      await click(t, 'The River Gate, Reading now · 24% read');
      expect(button('Chapter 1'), findsOneWidget);
      for (var i = 0; i < 3; i++) {
        await click(t, 'Back');
      }
      expect(t.widget<TextField>(field).controller!.text, 'Mae');
      expect(button('The River Gate'), findsNothing);
      expect(button('Mae Linden').hitTestable(), findsOneWidget);
      await click(t, 'Clear search');
      expect(t.widget<TextField>(field).controller!.text, isEmpty);
      expect(t.widget<TextField>(field).focusNode!.hasFocus, isTrue);
      await click(t, 'Back');
      expect(button('Details'), findsOneWidget);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets('Search jacket returns after leaving Details through Home', (
    t,
  ) async {
    await openPhone(t);
    await click(t, 'Search');
    await enter(t, 'river');
    final cover = find.descendant(
      of: find.byType(BookMatch),
      matching: find.byType(BookCover),
    );
    expect(cover, findsOneWidget);
    final bounds = t.getRect(cover);
    final match = t.widget<BookCover>(cover);
    match.session.rememberCover(
      match.book.id,
      const ResizeImage(AssetImage('assets/river-gate.jpg'), width: 60),
    );
    expect(match.session.lastCover(match.book.id), isNotNull);
    await click(t, 'The River Gate');
    await click(t, 'Listen');
    await click(t, 'Minimize');
    await click(t, 'Home');
    await click(t, 'Search');
    expect(button('The River Gate'), findsOneWidget);
    expect(cover, findsOneWidget);
    expect(t.getRect(cover), bounds);
    await click(t, 'The River Gate');
    await click(t, 'Back');
    expect(t.getRect(cover), bounds);
    await t.pumpWidget(const SizedBox.shrink());
  });

  testWidgets('Library and Search stay distinct on the nested portrait dock', (
    t,
  ) async {
    await openPhone(t);
    await click(t, 'Search');
    await enter(t, 'Mae');
    await click(t, 'Mae Linden');
    await click(t, 'The Harbour novels, See all');
    await click(t, 'Search');
    expect(button('Mae Linden').hitTestable(), findsOneWidget);
    await click(t, 'Mae Linden');
    await click(t, 'Library');
    expect(find.byType(AuthorShelves), findsNothing);
    expect(button('Clear search'), findsNothing);
    expect(button('Search').hitTestable(), findsOneWidget);
    await t.pumpWidget(const SizedBox.shrink());
  });

  testWidgets(
    'At double type size a volume can scroll above the dock and hold its place',
    (t) async {
      await openPhone(t);
      t.platformDispatcher.textScaleFactorTestValue = 2;
      addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
      await click(t, 'Search');
      await enter(t, 'Mae');
      await click(t, 'Mae Linden');
      await click(t, 'The Harbour novels, See all');
      final volume = button('The River Gate Book 2  ·  24% read');
      await t.dragUntilVisible(
        volume,
        find.byType(PhoneCollectionHeading),
        const Offset(0, -320),
        maxIteration: 8,
      );
      await t.ensureVisible(volume);
      await t.dragFrom(const Offset(175, 485), const Offset(0, -210));
      await t.pumpAndSettle();
      final y = t.getCenter(volume).dy;
      expect(y, lessThan(t.getTopLeft(button('Search')).dy));
      await t.tap(volume);
      await t.pumpAndSettle();
      expect(button('Chapter 1'), findsOneWidget);
      await click(t, 'Back');
      expect(t.getCenter(volume).dy, closeTo(y, 1));
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  test(
    'Search keeps exact book names and ambiguous names out of collection promotion',
    () {
      final data = wire.SearchResults.fromJson({
        'query': 'river',
        'books': [
          {'id': 'river', 'title': 'River', 'library': 'Stories'},
        ],
        'authors': [
          {'id': '1', 'name': 'River'},
          {'id': '2', 'name': 'Mae Linden'},
          {'id': '3', 'name': 'Mara Pons'},
        ],
        'series': [
          {'id': '12', 'name': 'Harbour views'},
        ],
      });
      final hits = SearchResults(Matches(data), const [], false);
      expect(hits.collectionFor('River'), isNull);
      expect(hits.collectionFor('Ma'), isNull);
      expect(hits.collectionFor('M'), isNull);
      expect(hits.collectionFor('  LIN ')?.id, '2');
      expect(hits.collectionFor('harbour')?.id, '12');
      expect(hits.collectionFor('Mara Pons')?.id, '3');
    },
  );
}
