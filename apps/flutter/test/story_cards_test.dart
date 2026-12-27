import 'dart:convert';
import 'dart:io';

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart' show Json;
import 'package:wordperch_playground/domain/stage_event.dart';
import 'package:wordperch_playground/reader/answers/card.dart';
import 'package:wordperch_playground/reader/answers/prose.dart';
import 'package:wordperch_playground/reader/chat/answer_chart.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/live/stage/copy.dart';
import 'package:wordperch_playground/reader/live/stage/kept.dart';
import 'package:wordperch_playground/reader/television.dart';
import 'package:wordperch_playground/reader/wide/escape.dart';
import 'package:wordperch_playground/ui/a2ui/stage_catalog.dart';
import 'package:wordperch_playground/ui/a2ui/stage_show.dart';
import 'package:wordperch_playground/ui/cover_tint.dart';
import 'package:wordperch_playground/ui/stage/anchors.dart';
import 'package:wordperch_playground/ui/stage/count.dart';
import 'package:wordperch_playground/ui/stage/dial.dart';
import 'package:wordperch_playground/ui/stage/edge.dart';
import 'package:wordperch_playground/ui/stage/edge_words.dart' show StageArea;
import 'package:wordperch_playground/ui/stage/look.dart';
import 'package:wordperch_playground/ui/stage/passage.dart';
import 'package:wordperch_playground/ui/stage/passage_painter.dart';
import 'package:wordperch_playground/ui/stage/place.dart';
import 'package:wordperch_playground/ui/stage/ties.dart';
import 'package:wordperch_playground/ui/tones.dart';

import 'support/phone_tour.dart';

final samples =
    jsonDecode(File('../../tests/fixtures/cards/stage.json').readAsStringSync())
        as Json;
final cards = (samples['cards'] as List).cast<Json>();

const drawings = <String, Type>{
  'Passage': PassagePicture,
  'Edge': EdgePicture,
  'Ties': TiesPicture,
  'Place': PlacePicture,
  'Count': CountPicture,
};

const screens = <String, Size>{
  'phone': Size(402, 874),
  'tablet': Size(834, 1194),
  'tv': Size(960, 540),
  'web': Size(1440, 900),
};

Json moment(Json card, {Json body = const {}, Json? data}) => {
  'surface': 'one',
  'plain': card['plain'],
  'source': 'quoted',
  'chapter': 2,
  'messages': [
    {
      'version': '1.0',
      'createSurface': {
        'surfaceId': 'one',
        'catalogId': stageCatalogId,
        'components': [stageRoot('${card['card']}')],
        'dataModel': data ?? card['data'],
        ...body,
      },
    },
  ],
};

class Shown {
  Shown(this.tester);
  final WidgetTester tester;
  final asked = <String>[];
  final pages = GlobalKey<NavigatorState>();

  static void screen(WidgetTester tester, Size size) {
    tester.view
      ..physicalSize = size
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
  }

  Future<void> show(
    List<Widget> page, {
    bool tv = false,
    double textScale = 1,
    bool still = false,
  }) async {
    await tester.pumpWidget(
      MaterialApp(
        builder: (context, child) {
          final media = MediaQuery(
            data: MediaQuery.of(context).copyWith(
              textScaler: TextScaler.linear(textScale),
              disableAnimations: still,
            ),
            child: child!,
          );
          return tv
              ? Television(child: media)
              : EscapeCloses(pages: () => pages.currentState, child: media);
        },
        navigatorKey: pages,
        home: Material(
          color: Tones.dark.navigationCanvas,
          child: SingleChildScrollView(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: page,
            ),
          ),
        ),
      ),
    );
    await settle();
  }

  Future<void> settle() async {
    for (var i = 0; i < 12; i++) {
      await tester.pump(const Duration(milliseconds: 250));
    }
  }

  PictureCard card(Json moment) => PictureCard(moment, null, ask: asked.add);
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  test('the sample cards use every field on the list, with two books each', () {
    for (final MapEntry(key: kind, value: fields) in stageProps.entries) {
      final own = cards.where((card) => card['card'] == kind);
      expect({for (final card in own) card['book']}, {'novel', 'handbook'});
      for (final card in own) {
        expect((card['data'] as Json).keys, containsAll(fields), reason: kind);
      }
    }
    expect(drawings.keys, stageProps.keys);
  });

  for (final MapEntry(key: name, value: size) in screens.entries) {
    testWidgets('every card is drawn and opens on a $name', (tester) async {
      Shown.screen(tester, size);
      for (final card in cards) {
        final shown = Shown(tester);
        final reason = '${card['card']} from the ${card['book']} on a $name';
        await shown.show([shown.card(moment(card))], tv: name == 'tv');
        expect(
          find.byType(drawings[card['card']]!),
          findsOneWidget,
          reason: reason,
        );
        expect(
          find.bySemanticsLabel(card['plain'] as String),
          findsOneWidget,
          reason: reason,
        );
        expect(
          find.descendant(
            of: find.byType(PictureCard),
            matching: find.byType(ClipPath),
          ),
          findsOneWidget,
          reason: '$reason stays inside its card',
        );
        expect(tester.takeException(), isNull, reason: reason);
        final context = tester.element(find.byType(PictureCard));
        openKept(context, [moment(card)], null, 0);
        await shown.settle();
        expect(tester.takeException(), isNull, reason: '$reason, opened');
        await tester.pumpWidget(const SizedBox());
      }
    });
  }

  testWidgets('large text adds the words, and reduced motion draws at once', (
    tester,
  ) async {
    Shown.screen(tester, screens['phone']!);
    for (final card in cards) {
      final shown = Shown(tester);
      await shown.show([shown.card(moment(card))], textScale: 2, still: true);
      expect(find.text(card['plain'] as String), findsOneWidget);
      expect(find.byType(drawings[card['card']]!), findsOneWidget);
      expect(tester.hasRunningAnimations, isFalse, reason: '${card['card']}');
      expect(tester.takeException(), isNull, reason: '${card['card']}');
      await tester.pumpWidget(const SizedBox());
    }
  });

  testWidgets('a key opens every card and Back returns to it', (tester) async {
    Shown.screen(tester, screens['tv']!);
    for (final card in cards) {
      final shown = Shown(tester);
      await shown.show([shown.card(moment(card))], tv: true);
      await tester.sendKeyEvent(LogicalKeyboardKey.arrowDown);
      await shown.settle();
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      await shown.settle();
      expect(find.byType(PictureCard), findsNothing, reason: '${card['card']}');
      await tester.binding.handlePopRoute();
      await shown.settle();
      expect(find.byType(PictureCard), findsOneWidget);
      await tester.pumpWidget(const SizedBox());
    }
  });

  testWidgets('a screen reader hears each card once, between the words around '
      'it, and an opened one from top to bottom', (tester) async {
    Shown.screen(tester, screens['phone']!);
    final spoken = tester.ensureSemantics();
    List<String> heard() => [
      for (final node in tester.semantics.simulatedAccessibilityTraversal())
        if (node.label.isNotEmpty) node.label,
    ];
    for (final card in cards) {
      final shown = Shown(tester);
      final plain = card['plain'] as String;
      await shown.show([
        const Text('Before.'),
        shown.card(moment(card)),
        const Text('After.'),
      ]);
      expect(heard(), ['Before.', plain, 'After.'], reason: '${card['card']}');
      await tester.tap(find.byType(PictureCard));
      await shown.settle();
      expect(heard(), [
        'Close',
        '$plain\nChapter 2',
      ], reason: '${card['card']}');
      await tester.pumpWidget(const SizedBox());
    }
    spoken.dispose();
  });

  testWidgets('Tab reaches every card, Enter opens it and Escape closes it', (
    tester,
  ) async {
    Shown.screen(tester, screens['web']!);
    for (final card in cards) {
      final shown = Shown(tester);
      await shown.show([shown.card(moment(card))]);
      await tester.sendKeyEvent(LogicalKeyboardKey.tab);
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      await shown.settle();
      expect(find.byType(PictureCard), findsNothing, reason: '${card['card']}');
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await shown.settle();
      expect(
        find.byType(PictureCard),
        findsOneWidget,
        reason: '${card['card']}',
      );
      await tester.pumpWidget(const SizedBox());
    }
  });

  testWidgets('a card the app can’t draw shows its words', (tester) async {
    Shown.screen(tester, screens['phone']!);
    for (final card in cards) {
      final broken = <String, Json>{
        'unknown card': {
          'components': [
            {'id': 'root', 'component': 'Hologram'},
          ],
        },
        'another list': {'catalogId': 'https://wordperch.app/a2ui/stage/2'},
        'half arrived': {'components': <Object?>[]},
        'nothing in it': {'components': null},
      };
      for (final MapEntry(key: how, value: body) in broken.entries) {
        final shown = Shown(tester);
        await shown.show([shown.card(moment(card, body: body))]);
        expect(find.text(card['plain'] as String), findsOneWidget, reason: how);
        expect(find.byType(drawings[card['card']]!), findsNothing, reason: how);
        expect(tester.takeException(), isNull, reason: how);
        await tester.pumpWidget(const SizedBox());
      }
    }
  });

  testWidgets('a missing field leaves the rest of the card standing', (
    tester,
  ) async {
    Shown.screen(tester, screens['phone']!);
    for (final card in cards) {
      final data = card['data'] as Json;
      for (final field in data.keys) {
        final shown = Shown(tester);
        await shown.show([
          shown.card(moment(card, data: {...data}..remove(field))),
        ]);
        final reason = '${card['card']} without $field';
        expect(tester.takeException(), isNull, reason: reason);
        expect(
          find.bySemanticsLabel(card['plain'] as String),
          findsOneWidget,
          reason: reason,
        );
        await tester.pumpWidget(const SizedBox());
      }
    }
  });

  testWidgets('an instruction inside a card is only words', (tester) async {
    Shown.screen(tester, screens['phone']!);
    final planted = samples['instruction'] as String;
    Object? plant(Object? value) => switch (value) {
      final String _ => planted,
      final List<Object?> rows => [for (final row in rows) plant(row)],
      final Map<Object?, Object?> row => {
        for (final MapEntry(:key, :value) in row.entries)
          '$key': key == 'id' || key == 'from' || key == 'to'
              ? value
              : plant(value),
      },
      _ => value,
    };
    for (final card in cards) {
      final shown = Shown(tester);
      await shown.show([
        shown.card(
          moment({
            ...card,
            'plain': planted,
          }, data: plant(card['data'])! as Json),
        ),
      ]);
      expect(find.bySemanticsLabel(planted), findsOneWidget);
      expect(shown.asked, isEmpty, reason: '${card['card']}');
      expect(tester.takeException(), isNull, reason: '${card['card']}');
      await tester.pumpWidget(const SizedBox());
    }
  });

  testWidgets('long names fit over the book’s edge in a chat', (tester) async {
    Shown.screen(tester, screens['phone']!);
    final card = cards.firstWhere(
      (card) => card['card'] == 'Edge' && card['book'] == 'novel',
    );
    for (final (first, second) in [
      ('Elizabeth Bennet', 'Fitzwilliam Darcy'),
      ('Count Alexei Kirillovich Vronsky', 'Anna Arkadyevna Karenina'),
    ]) {
      for (final open in ['', 'moment-1']) {
        final data = {
          ...card['data'] as Json,
          'open': open,
          'people': [
            {'id': 'a', 'name': first, 'on': const <Object?>[]},
            {'id': 'b', 'name': second, 'on': const <Object?>[]},
          ],
        };
        final shown = Shown(tester);
        await shown.show([shown.card(moment(card, data: data))]);
        expect(find.text(first), findsOneWidget);
        expect(
          tester
              .renderObject<RenderParagraph>(find.text(first))
              .didExceedMaxLines,
          isFalse,
        );
        expect(tester.takeException(), isNull, reason: '$first, $open');
        await tester.pumpWidget(const SizedBox());
      }
    }
  });

  testWidgets('a long quote leaves room for the drawing in a chat', (
    tester,
  ) async {
    Shown.screen(tester, screens['phone']!);
    final lines = [
      for (final length in [90, 180, 320, 600])
        ('The tide was loud at the landing, and nobody spoke. ' * 12).substring(
          0,
          length,
        ),
    ];
    for (final card in cards) {
      final data = card['data'] as Json;
      final long = card['card'] == 'Passage' ? 'quote' : 'line';
      if (!data.containsKey(long)) continue;
      for (final line in lines) {
        final shown = Shown(tester);
        await shown.show([
          shown.card(moment(card, data: {...data, long: line})),
        ]);
        final reason = '${card['card']} with ${line.length} characters';
        expect(tester.takeException(), isNull, reason: reason);
        await tester.pumpWidget(const SizedBox());
      }
    }
  });

  testWidgets('a second quote stays below the first and inside the card', (
    tester,
  ) async {
    const look = Size(370, 268);
    final style = StageLook.from(
      Tones.phoneDark,
      const CoverTint(Colors.teal, Colors.brown, false),
    );
    const sentence = 'The tide was loud at the landing. ';
    for (final (first, second) in [(2, 1), (6, 1), (3, 4), (8, 8)]) {
      final set = PassageType(
        look: style,
        size: look,
        scaler: TextScaler.noScaling,
        heading: 'Chapter 3',
        words: sentence * first,
        quote: (sentence * first).trim(),
        echo: (sentence * second).trim(),
        echoFrom: 'Chapter 1',
      );
      final label = set.echoTop - set.echoFrom!.height - 10;
      expect(label, greaterThan(set.quoteAnchor.box.bottom));
      expect(
        set.echoTop + set.echo!.height,
        lessThanOrEqualTo(look.height),
        reason: '$first and $second sentences',
      );
      set.dispose();
    }
  });

  testWidgets('a card arriving below the words doesn’t move them, and a '
      'corrected one replaces it', (tester) async {
    Shown.screen(tester, screens['phone']!);
    final shown = Shown(tester);
    const words = Text('Mara found the key.');
    final [first, second] = [
      for (final card in cards)
        if (card['card'] == 'Ties') moment(card),
    ];
    await shown.show([words]);
    final spot = tester.getTopLeft(find.byWidget(words));
    await shown.show([words, shown.card(first)]);
    expect(tester.getTopLeft(find.byWidget(words)), spot);
    final drawn = tester.getSize(find.byType(PictureCard));
    await shown.show([words, shown.card(second)]);
    expect(tester.getTopLeft(find.byWidget(words)), spot);
    expect(tester.getSize(find.byType(PictureCard)), drawn);
    final ties = tester.widget<TiesPicture>(find.byType(TiesPicture));
    expect(ties.nodes.first.name, 'Warm spring');
  });

  testWidgets('a chart block is drawn as bars, also from older chats', (
    tester,
  ) async {
    Shown.screen(tester, screens['phone']!);
    final shown = Shown(tester);
    for (final block in [
      '```chart\nMara: 12\nJory: 5\n```',
      '```\nMara ████████ 12\nJory ███ 5\n```',
    ]) {
      await shown.show([AnswerProse(block)]);
      final chart = tester.widget<AnswerChart>(find.byType(AnswerChart));
      expect(
        [for (final row in chart.rows) (row.label, row.amount)],
        [('Mara', 12.0), ('Jory', 5.0)],
      );
    }
  });

  testWidgets('a number the reader moved stays when the agent changes the '
      'picture, and the app works out the rest', (tester) async {
    final card = cards.firstWhere(
      (card) => card['card'] == 'Count' && card['book'] == 'handbook',
    );
    final data = {
      ...card['data'] as Json,
      'hidden': false,
      'time': 7,
      'kept': 1,
    };
    final show = StageShow()
      ..apply(StageEvent.fromJson(moment(card, data: data)));
    addTearDown(show.dispose);
    final tone = Tones.contrast;
    await tester.pumpWidget(
      MaterialApp(
        home: Material(
          child: ListenableBuilder(
            listenable: show,
            builder: (context, _) => StageScope(
              look: StageLook.from(
                tone,
                CoverTint(tone.secondary, tone.secondary, false),
              ),
              anchors: StageAnchors(),
              copy: ReaderStageCopy(context.words),
              still: true,
              settled: true,
              touch: (_, _, _) {},
              child: StageArea(show.live!.view),
            ),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
    final view = show.live!.view;
    final dial = find.byType(StageDial);
    double value() => tester.widget<StageDial>(dial).value;
    expect(value(), 2);
    expect(find.text('3,000'), findsOneWidget);
    for (var i = 0; i < 2; i++) {
      tester.widget<StageDial>(dial)
        ..held(value() + .5)
        ..left(value() + .5);
      await tester.pumpAndSettle();
    }
    expect(value(), 3);
    expect(find.text('4,500'), findsOneWidget);

    show.apply(StageEvent.fromJson(moment(card, data: {...data, 'time': 14})));
    await tester.pumpAndSettle();
    expect(show.live!.view.key, view.key, reason: 'the same picture changed');
    expect(value(), 3);
    expect(find.text('13,500'), findsOneWidget);
  });

  test('a picture asks first, and the answer shows in the same picture', () {
    final card = cards.firstWhere(
      (card) => card['card'] == 'Count' && card['book'] == 'novel',
    );
    final data = {...card['data'] as Json, 'hidden': true};
    final show = StageShow()
      ..apply(StageEvent.fromJson(moment(card, data: data)));
    addTearDown(show.dispose);
    final picture = show.live!;
    expect(show.ask!.text, 'How many by the sixth spring?');
    expect(show.ask!.choices.map((choice) => choice.text), [
      'Ten',
      'More than fifty',
    ]);

    show.answered();
    expect(show.ask, isNull);
    expect(show.live, same(picture));
    expect(picture.sent['hidden'], isTrue);

    show.apply(
      StageEvent.fromJson(
        moment(card, data: {...data, 'hidden': false, 'ask': null}),
      ),
    );
    expect(show.live, same(picture));
    expect(picture.sent['hidden'], isFalse);
    expect(show.moments, isEmpty);
  });
}
