import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/domain/print_camera.dart';
import 'package:wordperch_playground/reader/tv/panel.dart';
import 'package:wordperch_playground/reader/tv/print.dart';
import 'package:wordperch_playground/reader/tv/print_end.dart';
import 'package:wordperch_playground/reader/tv/print_view.dart';
import 'package:wordperch_playground/reader/tv/row.dart';

import 'support/couch.dart';
import 'support/phone_tour.dart';
import 'support/tv_sofa.dart';

const left = LogicalKeyboardKey.arrowLeft,
    right = LogicalKeyboardKey.arrowRight;
const up = LogicalKeyboardKey.arrowUp, down = LogicalKeyboardKey.arrowDown;
const ok = LogicalKeyboardKey.select, menu = LogicalKeyboardKey.contextMenu;
const back = LogicalKeyboardKey.escape;

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> printed(
    WidgetTester tester,
    Future<void> Function(TvSofa sofa) body, {
    String layout = 'comic',
    double textScale = 1,
    Map<String, String> settings = const {},
    Map<String, Object> replies = const {},
  }) => TvSofa.run(
    tester,
    (sofa) async {
      await sofa.open();
      await sofa.tour.settle(20);
      expect(find.byType(TvPrint), findsOneWidget);
      await body(sofa);
    },
    layout: layout,
    textScale: textScale,
    settings: settings,
    replies: replies,
  );

  TvPrintView view(WidgetTester t) =>
      t.widget<TvPrintView>(find.byType(TvPrintView));
  List<int> pages(WidgetTester t) => view(t).views[view(t).current];
  PrintCamera camera(WidgetTester t) => view(t).camera;
  bool row(WidgetTester t) => t.widget<TvRow>(find.byType(TvRow)).shown;

  testWidgets('the cover is alone, then two pages lie open', (t) async {
    await printed(t, (sofa) async {
      expect(pages(t), [0]);
      expect(find.text('Page 1 of 3').last, findsOneWidget);
      await sofa.press(right);
      expect(pages(t), [1, 2]);
      final now = camera(t);
      expect(now.origin.dx + now.pages.first.width, closeTo(960, .01));
      expect(now.pages.first.height, 1080);
      await sofa.press(left);
      expect(pages(t), [0]);
      expect(row(t), isFalse);
    });
  });

  testWidgets('OK comes closer, the arrows look around, Back shows it all', (
    t,
  ) async {
    await printed(t, (sofa) async {
      await sofa.press(right);
      await sofa.press(ok);
      expect(camera(t).zoom, 1.6);
      expect((camera(t).page, camera(t).down), (0, 0.0));
      var steps = 0;
      while (camera(t).page == 0) {
        await sofa.press(down);
        expect(++steps, lessThan(8));
      }
      expect((camera(t).page, camera(t).down), (1, 0.0));
      await sofa.press(up);
      expect((camera(t).page, camera(t).down), (0, 1.0));
      await sofa.press(back);
      expect(camera(t).zoom, 1);
      expect(pages(t), [1, 2]);
    });
  });

  testWidgets('up from the top of a page reaches the foot of the last one', (
    t,
  ) async {
    await printed(t, (sofa) async {
      await sofa.press(right);
      await sofa.press(ok);
      await sofa.press(up);
      expect(pages(t), [0]);
      expect((camera(t).zoom, camera(t).down), (1.6, 1.0));
      await sofa.press(down);
      expect(pages(t), [1, 2]);
      expect(camera(t).down, 0);
    });
  });

  testWidgets('a comic read from the right turns with Left', (t) async {
    await printed(
      t,
      settings: {
        'comic.direction@series:sky harbor': 'rtl',
        'comic.direction@book:test': 'rtl',
      },
      (sofa) async {
        await sofa.press(left);
        expect(pages(t), [1, 2]);
        expect(view(t).rtl, isTrue);
        await sofa.press(right);
        expect(pages(t), [0]);
      },
    );
  });

  testWidgets('the row names what is lit and Back puts it away', (t) async {
    await printed(t, (sofa) async {
      await sofa.press(down);
      expect(row(t), isTrue);
      expect(Couch(t).lit, ['Pages']);
      await sofa.press(right);
      expect(Couch(t).lit, ['Add bookmark']);
      await sofa.press(ok);
      await sofa.tour.settle(10);
      expect(Couch(t).lit, ['Remove bookmark']);
      await sofa.press(back);
      expect(row(t), isFalse);
      await sofa.press(menu);
      await t.pump(const Duration(seconds: 7));
      expect(row(t), isFalse);
    });
  });

  testWidgets('any page is one press away', (t) async {
    await printed(t, (sofa) async {
      await sofa.press(down);
      await sofa.press(ok);
      await sofa.tour.settle(10);
      expect(find.byType(TvPanel), findsOneWidget);
      expect(Couch(t).lit, ['Page 1 of 3']);
      await sofa.press(right, 2);
      expect(Couch(t).lit, ['Page 3 of 3']);
      await sofa.press(ok);
      await sofa.tour.settle(10);
      expect(find.byType(TvPanel), findsNothing);
      expect(pages(t), [1, 2]);
    });
  });

  testWidgets('one page at a time is a choice', (t) async {
    await printed(t, (sofa) async {
      await sofa.press(down);
      await sofa.press(right, 3);
      expect(Couch(t).lit, ['Display']);
      await sofa.press(ok);
      await sofa.tour.settle(10);
      await sofa.press(right);
      await t.binding.handlePopRoute();
      await sofa.tour.settle(10);
      expect(Couch(t).lit, ['Display']);
      await sofa.press(back);
      await sofa.press(right);
      expect(pages(t), [1]);
    });
  });

  testWidgets('the last page leads to the next issue', (t) async {
    await printed(
      t,
      replies: {
        'display/books/test/next-issue': () => http.Response(
          jsonEncode({
            'book': {'id': 'two', 'title': 'Sky Harbor 4', 'library': 'Home'},
            'skipped': [3],
          }),
          200,
        ),
      },
      (sofa) async {
        await sofa.press(right, 2);
        await sofa.tour.settle(10);
        expect(find.byType(TvPrintEnd), findsOneWidget);
        expect(Couch(t).lit, hasLength(1));
        await sofa.press(back);
        expect(find.byType(TvPrintEnd), findsNothing);
        expect(pages(t), [1, 2]);
      },
    );
  });

  testWidgets('the phone turns the pages too', (t) async {
    await printed(t, (sofa) async {
      sofa.controls.nextPage();
      await sofa.tour.settle(6);
      expect(pages(t), [1, 2]);
      sofa.controls.previousPage();
      await sofa.tour.settle(6);
      expect(pages(t), [0]);
    });
  });

  testWidgets('a scanned book has no text view, and large text fits', (
    t,
  ) async {
    await printed(t, layout: 'pdf-scan', textScale: 2, (sofa) async {
      await sofa.press(down);
      final names = [
        for (final group in t.widget<TvRow>(find.byType(TvRow)).groups)
          for (final item in group) item.name,
      ];
      expect(names, isNot(contains('Text view')));
      expect(names, isNot(contains('Contents')));
      await sofa.press(ok);
      await sofa.tour.settle(10);
      expect(t.takeException(), isNull);
    });
  });

  testWidgets('a book of words goes to its printed pages and back', (t) async {
    await TvSofa.run(t, layout: 'pdf', (sofa) async {
      await sofa.open();
      expect(find.byType(TvPrint), findsNothing);
      await sofa.press(menu);
      while (Couch(t).lit.single != 'More') {
        await sofa.press(right);
      }
      await sofa.press(ok);
      await sofa.tour.settle(10);
      while (Couch(t).lit.single != 'Original pages') {
        await sofa.press(down);
      }
      await sofa.press(ok);
      await sofa.tour.settle(20);
      expect(find.byType(TvPrint), findsOneWidget);
      await sofa.press(down);
      while (Couch(t).lit.single != 'Text view') {
        await sofa.press(right);
      }
      await sofa.press(ok);
      await sofa.tour.settle(20);
      expect(find.byType(TvPrint), findsNothing);
    });
  });
}
