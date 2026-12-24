import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/page_theme.dart';
import 'package:wordperch_playground/reader/chapter_end.dart';
import 'package:wordperch_playground/reader/corners/capsule.dart';
import 'package:wordperch_playground/reader/corners/place_pill.dart';
import 'package:wordperch_playground/reader/finished_book.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';
import 'package:wordperch_playground/ui/notebook/visuals/look.dart';

import 'support/phone_tour.dart';

class _Calls {
  int asked = 0, saved = 0;
  final felt = <String>[];

  Map<String, Object> get replies => {
    'editions/test/chapters/complete': () {
      asked++;
      return http.Response(
        '{"error":{"code":"chapter_not_read"}}',
        409,
        headers: {'content-type': 'application/json'},
      );
    },
    'PUT editions/test/progress': () {
      saved++;
      return null;
    },
  };
}

final pill = find.descendant(
  of: find.byType(PlacePill),
  matching: find.byType(GlassSurface),
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  const ahead = Offset(330, 500), behind = Offset(40, 500);

  Future<void> read(
    WidgetTester tester,
    String turn,
    Future<void> Function(PhoneTour tour, ReadingSession r, _Calls calls) body,
  ) {
    final calls = _Calls();
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      SystemChannels.platform,
      (call) async {
        if (call.method == 'HapticFeedback.vibrate') {
          calls.felt.add('${call.arguments}');
        }
        return null;
      },
    );
    return PhoneTour.run(
      tester,
      (tour) async {
        await tour.show(ReadingPage(tour.session, tour.book, null));
        await tour.settle(60);
        final page = find.byType(PageBody);
        await body(tour, tester.widget<PageBody>(page).reader, calls);
      },
      screen: const Size(402, 874),
      novel: SampleNovel(),
      replies: calls.replies,
      settings: {
        'reader.turn': turn,
        'reader.layout': turn == 'scroll' ? 'scroll' : 'pages',
      },
    );
  }

  Future<void> tap(PhoneTour tour, Offset place) async {
    await tour.tester.tapAt(place);
    await tour.settle(40);
  }

  Future<void> showControls(PhoneTour tour) =>
      tap(tour, const Offset(170, 430));

  for (final turn in ['slide', 'curl', 'fade']) {
    testWidgets('$turn: a chapter simply ends, the book has The End', (
      tester,
    ) async {
      await read(tester, turn, (tour, r, calls) async {
        r.seek(r.pages.current!.page(r.text.length).start);
        await tour.settle(60);
        expect(find.byType(ChapterEnd), findsNothing);
        expect(find.byType(QuietCapsule), findsOneWidget);
        expect(pill, findsOneWidget);

        await r.load(r.edition.chapters.length - 1, 0);
        await tour.settle(60);
        final last = r.pages.current!.page(r.text.length).start;
        r.seek(last);
        await tour.settle(60);
        expect(find.text('The End').hitTestable(), findsNothing);
        await tap(tour, ahead);
        expect(find.text('The End').hitTestable(), findsOneWidget);
        await showControls(tour);
        expect(find.byType(QuietCapsule), findsNothing);
        expect(pill, findsNothing);

        for (final leave in [
          () => tap(tour, ahead),
          () async {
            await tester.flingFrom(
              const Offset(300, 640),
              const Offset(-200, 0),
              900,
            );
            await tour.settle(40);
          },
        ]) {
          calls.felt.clear();
          await leave();
          expect(find.text('The End').hitTestable(), findsOneWidget);
          expect(calls.felt, ['HapticFeedbackType.heavyImpact']);
          expect(find.byType(FinishedBook), findsNothing);
        }

        await tap(tour, behind);
        expect(r.offset, last);
        expect(find.text('The End').hitTestable(), findsNothing);
        await showControls(tour);
        expect(find.byType(QuietCapsule), findsOneWidget);
        expect(pill, findsOneWidget);

        await tap(tour, ahead);
        expect(find.byType(FinishedBook), findsNothing);
        await tap(tour, tester.getCenter(find.text('Finish the book').last));
        expect(find.byType(FinishedBook), findsOneWidget);
      });
    });

    testWidgets('$turn: turning into a chapter saves the place at once', (
      tester,
    ) async {
      await read(tester, turn, (tour, r, calls) async {
        r.seek(r.pages.current!.page(r.text.length).start);
        await tour.settle(60);
        final before = calls.saved;
        await tester.tapAt(ahead);
        await tester.pump();
        await tester.pump();
        expect(r.section, 1);
        expect(calls.saved, before + 1);
        await tester.pump(const Duration(milliseconds: 20));
        expect(r.journal.saved?.href, r.edition.chapters[1]);
        expect(r.journal.saved?.offset, 0);
        expect(r.changed, isFalse);
        await tour.settle(40);
        expect(find.textContaining('hasn’t been read'), findsNothing);
      });
    });
  }

  testWidgets('Scroll saves at a crossing and asks once at the very end', (
    tester,
  ) async {
    await read(tester, 'scroll', (tour, r, calls) async {
      r.seek(r.pages.current!.page(r.text.length).start);
      await tour.settle(120);
      expect(find.byType(ChapterEnd), findsNothing);
      for (var i = 0; i < 8 && r.section == 0; i++) {
        await tester.dragFrom(const Offset(200, 600), const Offset(0, -200));
        await tester.pump(const Duration(milliseconds: 16));
      }
      await tester.pump(const Duration(milliseconds: 20));
      expect(r.journal.saved?.href, r.edition.chapters[1]);
      await tour.settle(120);

      await r.load(r.edition.chapters.length - 1, 0);
      await tour.settle(60);
      final asked = calls.asked;
      for (var i = 0; i < 14; i++) {
        await tester.dragFrom(const Offset(200, 600), const Offset(0, -400));
        await tour.settle(20);
      }
      expect(find.text('The End').hitTestable(), findsOneWidget);
      expect(calls.asked, asked + 1);
      expect(find.byType(FinishedBook), findsNothing);
    });
  });

  testWidgets('Finish the book wears each page theme, light and dark', (
    tester,
  ) async {
    await read(tester, 'slide', (tour, r, calls) async {
      await r.load(r.edition.chapters.length - 1, 0);
      await tour.settle(60);
      r.seek(r.pages.current!.page(r.text.length).start);
      await tour.settle(60);
      await tap(tour, ahead);
      final name = find.text('Finish the book').hitTestable();
      final fills = <Color>{};
      for (final theme in PageTheme.values) {
        for (final light in [true, false]) {
          r.restyle((look) {
            look
              ..chooseTheme(theme)
              ..chooseShade(light ? PageShade.light : PageShade.dark);
          });
          await tour.settle(60);
          final colors = theme.colors(light: light);
          final paper = Color(0xff000000 | colors.paper);
          final ink = Color(0xff000000 | colors.ink);
          final box = tester.widget<Container>(
            find.ancestor(of: name, matching: find.byType(Container)).first,
          );
          final fill = (box.decoration! as BoxDecoration).color!;
          final where = '${theme.name}, light: $light';
          expect(
            fill,
            Color.alphaBlend(ink.withValues(alpha: .1), paper),
            reason: where,
          );
          expect(contrastOf(ink, fill), greaterThan(4.5), reason: where);
          fills.add(fill);
        }
      }
      expect(fills, hasLength(12));
    });
  });
}
