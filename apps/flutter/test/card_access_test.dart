import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart' show Json;
import 'package:wordperch_playground/domain/stage_event.dart';
import 'package:wordperch_playground/reader/answers/card.dart';
import 'package:wordperch_playground/reader/couch/panes.dart';
import 'package:wordperch_playground/reader/couch/picture.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/live/stage/copy.dart';
import 'package:wordperch_playground/reader/live/stage/kept.dart';
import 'package:wordperch_playground/ui/a2ui/stage_show.dart';
import 'package:wordperch_playground/ui/clear_top.dart';
import 'package:wordperch_playground/ui/cover_tint.dart';
import 'package:wordperch_playground/ui/stage/anchors.dart';
import 'package:wordperch_playground/ui/stage/edge_words.dart' show StageArea;
import 'package:wordperch_playground/ui/stage/keys.dart';
import 'package:wordperch_playground/ui/stage/look.dart';
import 'package:wordperch_playground/ui/stage/place.dart';
import 'package:wordperch_playground/ui/stage/place_painter.dart';
import 'package:wordperch_playground/ui/stage/ties.dart';
import 'package:wordperch_playground/ui/tones.dart';

import 'support/broken_words.dart';
import 'support/phone_tour.dart';
import 'support/story_cards.dart';

const phones = [Size(402, 874), Size(320, 640)];
const sizes = [1.0, 1.4, 2.0, 3.12];
const sofaSizes = [1.0, 1.3, 2.0];

class Spoken extends StatefulWidget {
  const Spoken(
    this.card,
    this.touched, {
    this.settled = true,
    this.live = false,
    super.key,
  });
  final Json card;
  final List<String> touched;
  final bool settled, live;

  @override
  State<Spoken> createState() => _SpokenState();
}

class _SpokenState extends State<Spoken> {
  late final show = StageShow()
    ..apply(StageEvent.fromJson(moment(widget.card)));
  final anchors = StageAnchors();

  @override
  void dispose() {
    show.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return SizedBox(
      height: MediaQuery.sizeOf(context).height * .68,
      child: StageScope(
        look: StageLook.from(
          tone,
          CoverTint(tone.secondary, tone.secondary, false),
        ),
        anchors: anchors,
        copy: ReaderStageCopy(context.words),
        still: MediaQuery.disableAnimationsOf(context),
        settled: widget.settled,
        live: widget.live,
        touch: (thing, _, words) => widget.touched.add('$thing: $words'),
        child: StageArea(show.live!.view),
      ),
    );
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  List<SemanticsNode> heard(WidgetTester tester) => [
    ...tester.semantics.simulatedAccessibilityTraversal(),
  ];

  void whole(WidgetTester tester, String reason) {
    final ties = find.byType(TiesPicture);
    if (ties.evaluate().isEmpty) return;
    final names = find.descendant(
      of: ties,
      matching: find.byWidgetPredicate(
        (widget) => widget is Stack && widget.clipBehavior == Clip.none,
      ),
    );
    final picture = tester.getRect(ties).inflate(1);
    final boxes = [
      for (final element in names.evaluate().skip(1))
        tester.getRect(find.byElementPredicate((each) => each == element)),
    ];
    expect(boxes, isNotEmpty, reason: reason);
    for (final box in boxes) {
      expect(
        box.top >= picture.top && box.bottom <= picture.bottom,
        isTrue,
        reason: '$reason: a name at $box leaves its picture $picture',
      );
    }
  }

  void unfaded(WidgetTester tester, String reason) {
    final places = find.byType(PlacePicture);
    if (places.evaluate().isEmpty) return;
    if (tester.widget<PlacePicture>(places).focus != null) return;
    final names = find.byWidgetPredicate(
      (widget) => widget is CustomPaint && widget.painter is PlacePainter,
    );
    final canvas = TestRecordingCanvas();
    tester
        .widget<CustomPaint>(names)
        .painter!
        .paint(canvas, tester.getSize(names));
    final drawn = [
      for (final each in canvas.invocations) each.invocation.memberName,
    ];
    expect(drawn, contains(#drawParagraph), reason: reason);
    expect(drawn, isNot(contains(#saveLayer)), reason: '$reason: a name fades');
  }

  void readable(WidgetTester tester, String reason) {
    expect(tester.takeException(), isNull, reason: reason);
    expect(brokenWords(tester, upTo: 9), isEmpty, reason: reason);
    whole(tester, reason);
    unfaded(tester, reason);
    final drawn = [
      for (final element in find.byType(RichText).hitTestable().evaluate())
        if (element.renderObject case final RenderParagraph words
            when words.text.toPlainText().trim().length > 1)
          (
            words.text.toPlainText(),
            words.localToGlobal(Offset.zero) & words.size,
          ),
    ];
    for (final (i, (words, box)) in drawn.indexed) {
      for (final (other, place) in drawn.skip(i + 1)) {
        final shared = box.intersect(place);
        expect(
          shared.width > 4 && shared.height > 6,
          isFalse,
          reason: '$reason: "$words" lies over "$other"',
        );
      }
    }
  }

  Future<void> everyCard(
    WidgetTester tester,
    Future<void> Function(Shown shown, Json card, String name) body,
  ) async {
    for (final card in cards) {
      await body(Shown(tester), card, '${card['card']} from ${card['book']}');
      await tester.pumpWidget(const SizedBox());
    }
  }

  for (final size in phones) {
    for (final scale in sizes) {
      testWidgets('every card can be read at $scale on ${size.width}', (
        tester,
      ) async {
        Shown.screen(tester, size);
        await everyCard(tester, (shown, card, name) async {
          final plain = card['plain'] as String;
          await shown.show(
            [shown.card(moment(card))],
            textScale: scale,
            still: true,
          );
          readable(tester, '$name in a chat');
          openKept(
            tester.element(find.byType(PictureCard)),
            [moment(card)],
            null,
            0,
          );
          await shown.settle();
          readable(tester, '$name opened');
          final words = find.text(plain);
          expect(words, scale > 1.4 ? findsOneWidget : findsNothing);
          expect(
            find.ancestor(of: words, matching: find.byType(ClearTop)),
            scale > 1.4 ? findsOneWidget : findsNothing,
            reason: '$name scrolls under the clock',
          );
          if (scale > 1.4) {
            await tester.ensureVisible(find.text('Chapter 2').last);
            await shown.settle();
            readable(tester, '$name opened, at its end');
          }
          await shown.show(
            [Spoken(card, const [])],
            textScale: scale,
            still: true,
          );
          readable(tester, '$name in a conversation');
        });
      });
    }
  }

  testWidgets('a picture’s own words follow the reader’s text size', (
    tester,
  ) async {
    Shown.screen(tester, phones.first);
    await everyCard(tester, (shown, card, name) async {
      double tallest() => tester
          .widgetList<RichText>(find.byType(RichText))
          .map((words) => words.textScaler.scale(10))
          .reduce((a, b) => a > b ? a : b);
      await shown.show([Spoken(card, const [])], still: true);
      final plain = find.byType(RichText).evaluate().isEmpty;
      final before = plain ? 0.0 : tallest();
      await shown.show([Spoken(card, const [])], textScale: 1.4, still: true);
      if (!plain) expect(tallest(), greaterThan(before), reason: name);
    });
  });

  testWidgets('with reduced motion every picture stands still at once', (
    tester,
  ) async {
    Shown.screen(tester, phones.first);
    await everyCard(tester, (shown, card, name) async {
      await shown.show([shown.card(moment(card))], still: true);
      expect(tester.hasRunningAnimations, isFalse, reason: '$name in a chat');
      openKept(
        tester.element(find.byType(PictureCard)),
        [moment(card)],
        null,
        0,
      );
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 20));
      expect(tester.hasRunningAnimations, isFalse, reason: '$name opened');
      await shown.show([const SizedBox()], still: true);
      await tester.pumpWidget(const SizedBox());
      await tester.pumpWidget(
        MaterialApp(
          home: MediaQuery(
            data: MediaQueryData(size: phones.first, disableAnimations: true),
            child: Material(child: Spoken(card, const [], settled: false)),
          ),
        ),
      );
      await tester.pump(const Duration(milliseconds: 20));
      expect(
        tester.hasRunningAnimations,
        isFalse,
        reason: '$name arriving in a conversation',
      );
      await shown.settle();
    });
  });

  testWidgets('in a conversation every part has a name, and what can be '
      'pressed says what it asks and asks it', (tester) async {
    Shown.screen(tester, phones.first);
    final spoken = tester.ensureSemantics();
    await everyCard(tester, (shown, card, name) async {
      final touched = <String>[];
      await shown.show([Spoken(card, touched)], still: true);
      for (final node in heard(tester)) {
        final data = node.getSemanticsData();
        expect(data.label, isNotEmpty, reason: name);
        if (!data.hasAction(SemanticsAction.tap)) continue;
        expect(data.flagsCollection.isButton, isTrue, reason: data.label);
        expect(data.hint, isNotEmpty, reason: '$name: ${data.label}');
        touched.clear();
        node.owner!.performAction(node.id, SemanticsAction.tap);
        await shown.settle();
        expect(touched.single, endsWith(': ${data.hint}'), reason: name);
      }
    });
    spoken.dispose();
  });

  testWidgets('a screen reader never learns the name a picture leaves out', (
    tester,
  ) async {
    Shown.screen(tester, phones.first);
    final spoken = tester.ensureSemantics();
    final card = cards.singleWhere(
      (card) =>
          ((card['data'] as Json)['blanks'] as List?)?.isNotEmpty ?? false,
    );
    await Shown(tester).show([Spoken(card, const [])], still: true);
    final all = [for (final node in heard(tester)) node.label];
    final left = heard(tester)
        .singleWhere(
          (node) => node.label == 'A name left out. half of them leave',
        )
        .getSemanticsData();
    expect(left.hint, 'What belongs here?');
    expect(all.where((words) => words.contains('Swarm.')), isEmpty);
    spoken.dispose();
  });

  testWidgets('the book’s edge turns chapter by chapter and asks about one', (
    tester,
  ) async {
    Shown.screen(tester, phones.first);
    final spoken = tester.ensureSemantics();
    final card = cards.firstWhere((card) => card['card'] == 'Edge');
    final shown = Shown(tester);
    final touched = <String>[];
    await shown.show([Spoken(card, touched)], still: true);
    SemanticsNode book() =>
        heard(tester).singleWhere((node) => node.label == 'Chapters');
    Future<void> act(SemanticsAction action) async {
      final node = book();
      node.owner!.performAction(node.id, action);
      await shown.settle();
    }

    expect(book().value, 'Chapter 2. The Lamp');
    expect(book().getSemanticsData().hasAction(SemanticsAction.tap), isFalse);
    await act(SemanticsAction.increase);
    expect(book().value, startsWith('Chapter 3'));
    await act(SemanticsAction.decrease);
    await act(SemanticsAction.decrease);
    expect(book().value, startsWith('Chapter 1'));
    expect(
      book().getSemanticsData().hasAction(SemanticsAction.decrease),
      isFalse,
    );
    expect(touched, isEmpty);
    await act(SemanticsAction.tap);
    expect(touched, hasLength(1));
    spoken.dispose();
  });

  testWidgets('a keyboard turns the book’s edge and asks about a chapter', (
    tester,
  ) async {
    Shown.screen(tester, const Size(1440, 900));
    final spoken = tester.ensureSemantics();
    final card = cards.firstWhere((card) => card['card'] == 'Edge');
    final shown = Shown(tester);
    final touched = <String>[];
    await shown.show([Spoken(card, touched, live: true)], still: true);
    SemanticsNode book() =>
        heard(tester).singleWhere((node) => node.label == 'Chapters');
    Future<void> key(LogicalKeyboardKey key) async {
      await tester.sendKeyEvent(key);
      await shown.settle();
    }

    bool on() =>
        book().getSemanticsData().flagsCollection.isFocused.toBoolOrNull() ??
        false;
    for (var i = 0; i < 6 && !on(); i++) {
      await key(LogicalKeyboardKey.tab);
    }
    expect(on(), isTrue);
    final ring = find.byWidgetPredicate(
      (each) =>
          each is DecoratedBox &&
          each.position == DecorationPosition.foreground &&
          (each.decoration as BoxDecoration).border != null,
    );
    expect(ring, findsOneWidget);
    expect(book().value, 'Chapter 2. The Lamp');
    await key(LogicalKeyboardKey.enter);
    expect(touched, isEmpty);
    await key(LogicalKeyboardKey.arrowRight);
    expect(book().value, startsWith('Chapter 3'));
    await key(LogicalKeyboardKey.arrowLeft);
    await key(LogicalKeyboardKey.arrowDown);
    await key(LogicalKeyboardKey.arrowLeft);
    expect(book().value, startsWith('Chapter 1'));
    expect(on(), isTrue);
    await key(LogicalKeyboardKey.space);
    expect(touched, hasLength(1));
    spoken.dispose();
  });

  testWidgets('a keyboard reaches every part a finger can press, and only in '
      'a live conversation', (tester) async {
    Shown.screen(tester, const Size(1440, 900));
    var opened = 0;
    await everyCard(tester, (shown, card, name) async {
      final touched = <String>[];
      List<Focus> stops() => [
        for (final each in tester.widgetList<Focus>(
          find.descendant(
            of: find.byType(StageKeys),
            matching: find.byType(Focus),
          ),
        ))
          if (each.canRequestFocus) each,
      ];
      await shown.show([Spoken(card, touched)], still: true);
      expect(stops(), isEmpty, reason: '$name is only looked at');
      await shown.show([Spoken(card, touched, live: true)], still: true);
      final pressed = find.descendant(
        of: find.byType(Spoken),
        matching: find.byWidgetPredicate(
          (each) =>
              each is GestureDetector &&
              (each.onTap != null ||
                  each.onTapUp != null ||
                  each.onHorizontalDragUpdate != null),
        ),
      );
      for (final part in pressed.evaluate()) {
        expect(
          part.findAncestorWidgetOfExactType<StageKeys>(),
          isNotNull,
          reason: '$name can be pressed only with a finger',
        );
      }
      if (pressed.evaluate().isEmpty) {
        expect(stops(), isEmpty, reason: name);
        return;
      }
      expect(stops(), isNotEmpty, reason: name);
      opened++;
      for (var i = 0; i < stops().length; i++) {
        await tester.sendKeyEvent(LogicalKeyboardKey.tab);
        await shown.settle();
        await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
        await tester.sendKeyEvent(LogicalKeyboardKey.enter);
        await shown.settle();
        if (touched.isNotEmpty) continue;
        await tester.sendKeyEvent(LogicalKeyboardKey.arrowLeft);
        await tester.sendKeyEvent(LogicalKeyboardKey.enter);
        await shown.settle();
      }
      expect(touched, isNotEmpty, reason: name);
      expect(tester.takeException(), isNull, reason: name);
    });
    expect(opened, greaterThan(cards.length ~/ 2));
  });

  testWidgets('Tab only stops where its frame can be seen, and the frame '
      'leaves a name some room', (tester) async {
    final hives = cards.lastWhere((card) => card['card'] == 'Place');
    final ties = cards.firstWhere((card) => card['card'] == 'Ties');
    var left = 0;
    for (final size in [phones.first, const Size(1440, 900)]) {
      Shown.screen(tester, size);
      for (final card in [hives, ties]) {
        final shown = Shown(tester);
        await shown.show([Spoken(card, [], live: true)], still: true);
        final view = tester.getRect(find.byType(StageArea));
        final stops = tester.widgetList<StageKeys>(find.byType(StageKeys));
        final reached = stops.where((stop) => stop.press != null);
        left += stops.length - reached.length;
        expect(reached, isNotEmpty);
        for (var i = 0; i < reached.length; i++) {
          await tester.sendKeyEvent(LogicalKeyboardKey.tab);
          await shown.settle();
          final ring = find.byWidgetPredicate(
            (each) =>
                each is DecoratedBox &&
                each.position == DecorationPosition.foreground &&
                (each.decoration as BoxDecoration).border != null,
          );
          expect(ring, findsOneWidget);
          final seen = tester.getRect(ring).intersect(view);
          expect(seen.width, greaterThanOrEqualTo(24), reason: '$size $i');
          expect(seen.height, greaterThanOrEqualTo(24), reason: '$size $i');
          if (card == ties) {
            final box = tester.widget<DecoratedBox>(ring).decoration;
            final line = (box as BoxDecoration).border! as Border;
            expect(line.top.strokeInset, lessThanOrEqualTo(-4));
          }
        }
      }
    }
    expect(left, isPositive);
  });

  for (final scale in sofaSizes) {
    testWidgets('on a TV every picture opens whole at $scale, and the remote '
        'reads it and goes back', (tester) async {
      Shown.screen(tester, const Size(1920, 1080));
      final spoken = tester.ensureSemantics();
      await everyCard(tester, (shown, card, name) async {
        final long = List.filled(9, card['plain'] as String).join(' ');
        for (final plain in [card['plain'] as String, long]) {
          await shown.show(
            [
              Builder(
                builder: (context) => Focus(
                  autofocus: true,
                  onKeyEvent: (_, event) {
                    if (event is! KeyDownEvent) return KeyEventResult.ignored;
                    showCouchPicture(context, {
                      ...moment(card),
                      'plain': plain,
                    });
                    return KeyEventResult.handled;
                  },
                  child: const Text('Open'),
                ),
              ),
            ],
            tv: true,
            textScale: scale,
            still: true,
          );
          await tester.sendKeyEvent(LogicalKeyboardKey.enter);
          await tester.pump();
          await tester.pump(const Duration(milliseconds: 20));
          expect(tester.hasRunningAnimations, isFalse, reason: name);
          await shown.settle();
          expect(tester.takeException(), isNull, reason: name);
          final picture = tester.getRect(find.byType(CouchPicture));
          expect(picture.top, greaterThanOrEqualTo(0), reason: name);
          expect(picture.bottom, lessThanOrEqualTo(1080), reason: name);
          expect(
            [for (final node in heard(tester)) node.label],
            [plain],
            reason: '$name is said once',
          );
          final step = find.byType(ReadStep);
          expect(
            Focus.of(tester.element(find.text(plain).last)).hasPrimaryFocus,
            isTrue,
            reason: name,
          );
          for (var i = 0; i < 12; i++) {
            await tester.sendKeyEvent(LogicalKeyboardKey.arrowDown);
            await shown.settle();
          }
          expect(tester.getRect(step).bottom, lessThanOrEqualTo(1080));
          await tester.binding.handlePopRoute();
          await shown.settle();
          expect(find.byType(CouchPicture), findsNothing);
          expect(
            Focus.of(tester.element(find.text('Open'))).hasPrimaryFocus,
            isTrue,
            reason: name,
          );
          await tester.pumpWidget(const SizedBox());
        }
      });
      spoken.dispose();
    });
  }
}
