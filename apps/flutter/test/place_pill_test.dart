import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/domain/drop_split.dart';
import 'package:wordperch_playground/reader/book_labels.dart';
import 'package:wordperch_playground/reader/chapter_name.dart';
import 'package:wordperch_playground/reader/contents/sheet.dart';
import 'package:wordperch_playground/reader/corners/gives_way.dart';
import 'package:wordperch_playground/reader/corners/icons.dart';
import 'package:wordperch_playground/reader/corners/place_pill.dart';
import 'package:wordperch_playground/reader/corners/room.dart';
import 'package:wordperch_playground/reader/corners/view_button.dart';
import 'package:wordperch_playground/reader/details.dart';
import 'package:wordperch_playground/reader/held_card.dart';
import 'package:wordperch_playground/reader/held_title.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/ui/glass_pane.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';
import 'package:wordperch_playground/ui/growing_glass.dart';
import 'package:wordperch_playground/ui/symbol_names.dart';

import 'support/phone_tour.dart';

const _pictures = String.fromEnvironment('PICTURES');
const _screen = Size(402, 874);
final _pill = find.byType(PlacePill);

Future<void> _reading(
  WidgetTester tester,
  Future<void> Function(PhoneTour tour) body, {
  double textScale = 1,
  Map<String, String> settings = const {},
}) => PhoneTour.run(
  tester,
  screen: _screen,
  textScale: textScale,
  settings: settings,
  (tour) async {
    await tour.visit(['book', 'test']);
    await tour.settle(20);
    await tour.tapStarting('Resume');
    await tour.settle(40);
    expect(find.byType(ReadingPage), findsOneWidget);
    await body(tour);
  },
);

Future<void> _view(PhoneTour tour, int rank) async {
  final home = CornerRoom.of(
    tour.tester.element(find.byType(ViewButton)),
  ).view.center;
  await tour.tester.tapAt(home);
  await tour.settle(40);
  await tour.tester.tapAt(DropSplit.middle(home, rank, 1));
  await tour.settle(60);
}

List<String> _lines(WidgetTester tester) => [
  for (final line in tester.widgetList<Text>(
    find.descendant(of: _pill, matching: find.byType(Text)),
  ))
    line.data ?? '',
];

String _under(WidgetTester tester) => _lines(tester).skip(1).join();

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('Page says the book, the chapter and the pages left', (
    tester,
  ) async {
    await _reading(tester, (tour) async {
      final lines = _lines(tester);
      expect(lines.first, tour.book.title);
      expect(
        _under(tester),
        matches(r'^The crossing · (Last page|(About )?\d+ pages? left)$'),
      );
    });
  });

  testWidgets('A name too long for the pill is cut at a word', (tester) async {
    const name = 'The House on the Far Bank of the Long Brown River';
    await _reading(tester, (tour) async {
      final r = tester.widget<PlacePill>(_pill).r;
      r
        ..contents = []
        ..sections = [
          for (final part in r.sections)
            {...part, 'title': name, 'chapter': null},
        ]
        ..refresh();
      await tour.settle(10);
      final said = _lines(tester)[1];
      expect(said, endsWith('…'));
      final kept = said.substring(0, said.length - 1);
      expect(name, startsWith('$kept '));
      expect(kept, startsWith('The House'));
      final drawn = tester.renderObject<RenderParagraph>(
        find.descendant(of: find.text(said), matching: find.byType(RichText)),
      );
      expect(drawn.didExceedMaxLines, isFalse);
      if (_pictures.isNotEmpty) {
        await tour.photograph('$_pictures/pill-cut.png');
      }
    });
  });

  testWidgets('A part without a name says only the book', (tester) async {
    await _reading(tester, (tour) async {
      final r = tester.widget<PlacePill>(_pill).r;
      expect(countsDown(r), isTrue);
      r
        ..contents = []
        ..sections = [
          for (final part in r.sections)
            {...part, 'title': '', 'chapter': null},
        ]
        ..refresh();
      await tour.settle(10);
      expect(countsDown(r), isFalse);
      expect(_lines(tester), [tour.book.title]);
      await _view(tour, 2);
      expect(_lines(tester), [tour.book.title]);
      await _view(tour, 1);
      expect(_lines(tester), [tour.book.title]);
    });
  });

  testWidgets('Focus says the minutes left, and nothing while words run', (
    tester,
  ) async {
    await _reading(tester, (tour) async {
      await _view(tour, 2);
      expect(_lines(tester).first, tour.book.title);
      expect(_under(tester), matches(r'^The crossing · \d+ min left$'));
      await tester.tapAt(const Offset(200, 430));
      await tour.settle(20);
      expect(tour.focused.playing, isTrue);
      expect(_pill.hitTestable(), findsNothing);
    });
  });

  testWidgets('Tapping opens the book page and going back keeps the word', (
    tester,
  ) async {
    await _reading(tester, (tour) async {
      await _view(tour, 2);
      final r = tour.focused, before = r.offset;
      await tester.tap(_pill);
      await tour.settle(30);
      expect(find.byType(BookDetails).hitTestable(), findsWidgets);
      expect(find.byType(ReadingPage, skipOffstage: false), findsOneWidget);
      await tester.binding.handlePopRoute();
      await tour.settle(30);
      expect(find.byType(BookDetails), findsNothing);
      expect(tour.focused, same(r));
      expect((r.offset, r.playing), (before, false));
    });
  });

  testWidgets('Reading the same book from its page returns to the reader', (
    tester,
  ) async {
    await _reading(tester, (tour) async {
      await tester.tap(_pill);
      await tour.settle(30);
      await tour.tapStarting('Resume');
      await tour.settle(30);
      expect(find.byType(BookDetails), findsNothing);
      expect(find.byType(ReadingPage).hitTestable(), findsOneWidget);
    });
  });

  testWidgets('Holding opens the card and back closes only the card', (
    tester,
  ) async {
    await _reading(tester, (tour) async {
      await tester.longPress(_pill);
      await tour.settle(20);
      expect(find.byType(HeldCard), findsOneWidget);
      expect(find.semantics.byLabel('Close book'), findsNothing);
      final glass = tester.element(find.byType(CornerSymbol).first);
      expect(GlassFade.of(glass), lessThan(.004));
      await tester.binding.handlePopRoute();
      await tour.settle(20);
      expect(find.byType(HeldCard), findsNothing);
      expect(find.byType(ReadingPage).hitTestable(), findsOneWidget);
    });
  });

  for (final (chapter, said) in [
    (null, [r'^\d+% read · \d+ min left in chapter$', r'left in the book$']),
    ('last', [r'^\d+% read$', r'left in the book$']),
  ]) {
    testWidgets('The card says each time once, in the ${chapter ?? 'first'} '
        'chapter', (tester) async {
      await _reading(tester, (tour) async {
        final r = tester.widget<PlacePill>(_pill).r;
        if (chapter != null) {
          await tester.runAsync<void>(() => r.load(r.sections.length - 1, 0));
          await tour.settle(40);
        }
        await tester.longPress(_pill);
        await tour.settle(20);
        final told = [
          for (final line in tester.widgetList<Text>(
            find.descendant(
              of: find.byType(HeldTitle),
              matching: find.byType(Text),
            ),
          ))
            line.data ?? '',
        ];
        expect(told.sublist(told.length - 2), [
          for (final line in said) matches(line),
        ]);
      });
    });
  }

  testWidgets('At large text the share and the time have their own lines', (
    tester,
  ) async {
    await _reading(tester, textScale: 1.7, (tour) async {
      await tester.longPress(_pill);
      await tour.settle(20);
      expect(find.textContaining(RegExp(r'^\d+% read$')), findsOneWidget);
      expect(
        find.textContaining(RegExp(r'^\d+ min left in chapter$')),
        findsOneWidget,
      );
    });
  });

  testWidgets('Close is back when the card has settled, never behind it', (
    tester,
  ) async {
    await _reading(tester, (tour) async {
      await tester.longPress(_pill);
      await tour.settle(40);
      final close = CornerRoom.of(tester.element(_pill)).close;
      final card = find.byType(GrowingGlass);
      double seen() =>
          GlassFade.of(tester.element(find.byType(CornerSymbol).first));
      await tester.tapAt(const Offset(201, 700));
      var frames = 0;
      while (card.evaluate().isNotEmpty) {
        await tester.pump(const Duration(milliseconds: 8));
        if (++frames > 200) fail('The card never closed.');
        if (seen() < .004 || card.evaluate().isEmpty) continue;
        final glass = RenderGlass.standing.firstWhere(
          (g) => g.host.findAncestorWidgetOfExactType<GrowingGlass>() != null,
        );
        for (final shape in glass.shown) {
          final at = shape.box.shift(glass.localToGlobal(Offset.zero));
          expect(at.overlaps(close), isFalse, reason: '$at at ${seen()}');
        }
      }
      expect(seen(), greaterThan(.9));
    });
  });

  testWidgets('Without a connection the pill opens the contents', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: _screen, (tour) async {
      await tour.show(ReadingPage(tour.session, tour.book, null));
      await tour.settle(40);
      await tester.tap(_pill);
      await tour.settle(20);
      expect(find.byType(ContentsSheet), findsOneWidget);
    });
  });

  testWidgets('A screen reader hears one button with its two choices', (
    tester,
  ) async {
    await _reading(tester, (tour) async {
      final heard = tester.getSemantics(
        find.descendant(of: _pill, matching: find.byType(MergeSemantics)).first,
      );
      expect(heard.label, startsWith('${tour.book.title}, The crossing'));
      final data = heard.getSemanticsData();
      expect(data.flagsCollection.isButton, isTrue);
      expect(data.hasAction(SemanticsAction.tap), isTrue);
      expect([
        for (final id in data.customSemanticsActionIds!)
          CustomSemanticsAction.getAction(id)!.label,
      ], containsAll(['About the book', 'Contents']));
    });
  });

  testWidgets('Listen keeps one line, and its title opens the contents', (
    tester,
  ) async {
    await _reading(tester, (tour) async {
      await _view(tour, 1);
      expect(_lines(tester), [matches(r'^\d+ min of listening left$')]);
      await tester.tap(
        find.bySemanticsLabel(RegExp(r'^The River Gate, .*\. Contents$')),
      );
      await tour.settle(20);
      expect(find.byType(ContentsSheet), findsOneWidget);
    });
  });

  testWidgets('In Listen the player gives way to the split, not to the card', (
    tester,
  ) async {
    await _reading(tester, (tour) async {
      await _view(tour, 1);
      double player() => tester
          .widget<AnimatedOpacity>(
            find
                .descendant(
                  of: find.byType(GivesWay),
                  matching: find.byType(AnimatedOpacity),
                )
                .first,
          )
          .opacity;
      await tester.longPress(_pill);
      await tour.settle(20);
      expect(find.byType(HeldCard), findsOneWidget);
      expect(player(), 1);
      await tester.binding.handlePopRoute();
      await tour.settle(20);
      await tester.tapAt(
        CornerRoom.of(tester.element(find.byType(ViewButton))).view.center,
      );
      await tour.settle(20);
      expect(player(), lessThan(.5));
    });
  });

  testWidgets('Resume wears the mark of the view it opens', (tester) async {
    await _reading(tester, (tour) async {
      final words = tester.element(_pill).words;
      for (final way in ReadingWay.values) {
        final (_, icon) = readingAction(words, way, true);
        expect(symbolNames[icon], way.mark);
      }
    });
  });

  testWidgets('The longest usual words fit at their full size', (tester) async {
    await _reading(tester, (tour) async {
      final under = tester
          .widgetList<Text>(
            find.descendant(of: _pill, matching: find.byType(Text)),
          )
          .last;
      final room = CornerRoom.of(tester.element(_pill)).topWidth - 32;
      for (final words in [
        'Chapter 23 · 12 pages left',
        'Chapter 23 · About 12 pages left',
        'Capítulo 23 · Quedan 12 páginas',
      ]) {
        final drawn = TextPainter(
          text: TextSpan(text: words, style: under.style),
          textDirection: TextDirection.ltr,
        )..layout();
        expect(drawn.width, lessThan(room), reason: words);
        drawn.dispose();
      }
    });
  });

  for (final (scale, layout) in [
    (1.0, 'paged'),
    (3.0, 'paged'),
    (1.0, 'scroll'),
    (3.0, 'scroll'),
  ]) {
    testWidgets('The pill stays between the buttons and off the text: '
        '$layout at $scale', (tester) async {
      await _reading(
        tester,
        textScale: scale,
        settings: {'reader.layout': layout},
        (tour) async {
          final room = CornerRoom.of(tester.element(find.byType(PageBody)));
          final pill = tester.getRect(_pill);
          expect(pill.height, greaterThanOrEqualTo(44));
          expect(pill.left, greaterThan(room.close.right));
          expect(pill.right, lessThan(room.bookmark.left));
          expect(pill.top, greaterThanOrEqualTo(59));
          expect(pill.bottom, lessThanOrEqualTo(room.top));
        },
      );
    });
  }
}
