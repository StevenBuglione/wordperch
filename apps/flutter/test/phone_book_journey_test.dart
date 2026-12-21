import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/domain/narration.dart';
import 'package:wordperch_playground/domain/reading_pace.dart';
import 'package:wordperch_playground/kit.dart';
import 'package:wordperch_playground/reader/book_material.dart';
import 'package:wordperch_playground/reader/cover_grid.dart';
import 'package:wordperch_playground/reader/display_options.dart';
import 'package:wordperch_playground/reader/listen_view.dart';
import 'package:wordperch_playground/reader/mini_player.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/page_timeline.dart';
import 'package:wordperch_playground/reader/page_underlay.dart';
import 'package:wordperch_playground/reader/phone_book_panel.dart';
import 'package:wordperch_playground/reader/reading_dock.dart';
import 'package:wordperch_playground/studio/library.dart';
import 'package:wordperch_playground/studio/sample_books.dart';
import 'package:wordperch_playground/studio/sample_chapter.dart';

import 'library_test.dart' show click;
import 'phone_playback_path_test.dart' show openPhone;
import 'review_test.dart' show button;

void main() {
  testWidgets('Sepia flows behind the timeline and the growing reading dock', (
    t,
  ) async {
    await openPhone(t);
    await click(t, 'Continue reading');
    final page = find.byType(PageBody);
    final reader = t.widget<PageBody>(page).reader;
    reader.adjust('theme', 'sepia');
    await t.pumpAndSettle();
    await t.tapAt(t.getRect(page).center);
    await t.pump(const Duration(milliseconds: 370));
    await t.pumpAndSettle();
    final panel = find.byType(PageUnderlay);
    expect(t.widget<PageUnderlay>(panel).paper, PageTone.sepia.background);
    expect(Tones.of(t.element(find.byType(ReadingDock))), Tones.paper);
    expect(
      t.widget<PageTimeline>(find.byType(PageTimeline)).foreground,
      PageTone.sepia.ink,
    );
    final before = t.getRect(panel);
    await click(t, 'Reading mode');
    final expanded = t.getRect(panel);
    expect(expanded.top, lessThan(before.top - 36));
    expect(expanded.bottom, closeTo(before.bottom, 1));
    await t.pumpWidget(const SizedBox.shrink());
  });

  testWidgets('Opening and closing the player preserves a scrolled shelf', (
    t,
  ) async {
    await openPhone(t);
    await click(t, 'Listen');
    await click(t, 'Minimize');
    final next = button('The Last Light');
    await t.dragFrom(const Offset(204, 435), const Offset(0, -248));
    await t.pumpAndSettle();
    final before = t.getRect(next);
    await click(t, 'Continue listening');
    await t.binding.handlePopRoute();
    await t.pumpAndSettle();
    expect(find.byType(MiniPlayer), findsNothing);
    expect(t.getRect(next).top, closeTo(before.top, 1));
    await t.pumpWidget(const SizedBox.shrink());
  });

  testWidgets('Phone header stays in place through the controls reveal', (
    t,
  ) async {
    await openPhone(t);
    await click(t, 'Continue reading');
    final title = find.text('The River Gate').hitTestable();
    final center = t.getCenter(title);
    final page = find.byType(PageBody);
    expect(find.byType(ReadingDock), findsNothing);
    await t.tapAt(t.getRect(page).center);
    await t.pump(const Duration(milliseconds: 370));
    await t.pumpAndSettle();
    expect(find.byType(ReadingDock), findsOneWidget);
    expect(t.getCenter(title).dx, closeTo(center.dx, 1));
    expect(t.getCenter(title).dy, closeTo(center.dy, 1));
    await t.pumpWidget(const SizedBox.shrink());
  });

  testWidgets('A book sheet can be swiped between sections and pulled down', (
    t,
  ) async {
    await openPhone(t);
    await click(t, 'Details');
    final chapter = t.getRect(button('Chapter 1'));
    await click(t, 'Details');
    await t.drag(button('Details').hitTestable(), const Offset(-170, 0));
    await t.pumpAndSettle();
    expect(find.byType(BookInformation), findsNothing);
    expect(find.byType(BookNotes), findsOneWidget);
    await t.fling(find.byType(BookNotes), const Offset(0, 430), 1350);
    await t.pumpAndSettle();
    expect(find.byType(PhoneBookPanel), findsNothing);
    expect(t.getRect(button('Chapter 1')), chapter);
    await t.pumpWidget(const SizedBox.shrink());
  });

  testWidgets(
    'Phone offers the same actions before and after opening the jacket',
    (t) async {
      await openPhone(t);
      final resume = t.getRect(button('Continue reading'));
      final listen = t.getRect(button('Listen'));
      expect(listen.left - resume.right, greaterThanOrEqualTo(10));
      expect(resume.center.dy, closeTo(listen.center.dy, 1));
      await click(t, 'Details');
      expect(
        t.getRect(button('Resume')).center.dy,
        closeTo(resume.center.dy, 12),
      );
      expect(
        t.getRect(button('Listen')).center.dx,
        closeTo(listen.center.dx, 2),
      );
      expect(
        t.getCenter(button('Details')).dy,
        closeTo(t.getCenter(button('Book actions')).dy, 1),
      );
      expect(button('Chapter 1').hitTestable(), findsOneWidget);
      await click(t, 'Back');
      await click(t, 'Listen');
      final player = t.widget<ListenView>(find.byType(ListenView)).reader;
      expect(player.playing, isFalse);
      await click(t, 'Minimize');
      expect(
        t.widget<MiniPlayer>(find.byType(MiniPlayer)).item.player.r,
        same(player),
      );
      expect(button('Listen'), findsNothing);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets(
    'Info, Notes and a cited passage return to the original chapter list',
    (t) async {
      await openPhone(t);
      await click(t, 'Details');
      final chapter = button('Chapter 1');
      final before = t.getRect(chapter);
      await click(t, 'Details');
      expect(find.byType(PhoneBookPanel), findsOneWidget);
      expect(find.text('Mae Linden'), findsWidgets);
      await click(t, 'Notes');
      final note = find.descendant(
        of: find.byType(BookNotes),
        matching: find.byType(Press),
      );
      expect(find.textContaining('The missing bridge'), findsOneWidget);
      await t.tap(note);
      await t.pumpAndSettle();
      expect(t.widget<PageBody>(find.byType(PageBody)).reader.href, 'a');
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(note, findsOneWidget);
      await click(t, 'Chapters');
      expect(t.getRect(chapter), before);
      await click(t, 'Notes');
      expect(note, findsOneWidget);
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(t.getRect(chapter), before);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets(
    'The full Continue Reading shelf and Library both restore their source',
    (t) async {
      await openPhone(t);
      final first = button('The Last Light');
      final position = t.getRect(first);
      await click(t, 'Continue Reading, See all');
      expect(find.byType(CoverGrid), findsOneWidget);
      await click(t, 'The Last Light');
      await click(t, 'Back');
      await click(t, 'Back');
      expect(t.getRect(first), position);
      await click(t, 'Library');
      final grid = find.byType(GridView);
      expect(grid, findsOneWidget);
      final target = button('The River Gate');
      final start = t.getRect(target);
      await t.drag(grid, const Offset(-115, 0));
      await t.pumpAndSettle();
      expect(t.getRect(target).left, lessThan(start.left));
      final visible = button('Orchard');
      final anchor = t.getRect(visible);
      await click(t, 'Orchard');
      await click(t, 'Back');
      expect(t.getRect(visible), anchor);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  test(
    'Studio estimates each chapter from the text that Listen narrates',
    () async {
      final api = StudioLibrary('standard').open(tv: false);
      addTearDown(api.close);
      final detail = await Catalog(api).details('test');
      final sections = (detail['sections'] as List)
          .cast<Map<String, dynamic>>();
      int total = 0;
      for (final section in sections) {
        final chapter = sampleChapter(
          section['title'] as String,
          fixtureBooks.first.line,
        );
        final count = NarrationTrack(chapter).words.length;
        expect(section['words'], count);
        expect(section['minutes'], const ReadingPace().minutes(count, null));
        total += count;
      }
      final book = CatalogBook.fromJson(detail['book'] as Map<String, dynamic>);
      expect(book.words, total);
      expect(book.wordsLeft, (total * (100 - book.percent) / 100).round());
    },
  );

  test(
    'Studio only shows the matching personal note on book details',
    () async {
      for (final (state, tv) in [
        ('standard', false),
        ('standard', true),
        ('restricted', false),
      ]) {
        final api = StudioLibrary(state).open(tv: tv);
        addTearDown(api.close);
        final catalog = Catalog(api);
        final first = await catalog.details('test');
        expect(
          first['notes'],
          tv || state == 'restricted' ? isEmpty : hasLength(1),
        );
        final other = await catalog.details('v9');
        expect(other['notes'], isEmpty);
      }
    },
  );

  testWidgets('A cover hold stays on Home until About the book is chosen', (
    t,
  ) async {
    await openPhone(t);
    final jacket = button('The River Gate').hitTestable().first;
    final center = t.getCenter(jacket);
    await t.longPress(jacket);
    await t.pumpAndSettle();
    expect(button('About the book').hitTestable(), findsOneWidget);
    await t.binding.handlePopRoute();
    await t.pumpAndSettle();
    expect(t.getCenter(jacket), center);
    expect(button('Book actions'), findsNothing);
    await t.pumpWidget(const SizedBox.shrink());
  });
}
