import 'dart:async';
import 'dart:convert';

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/notes.dart';
import 'package:wordperch_playground/reader/annotation_editor.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/live/stage.dart';
import 'package:wordperch_playground/reader/phone_book_panel.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/speech/retired_voices.dart';
import 'package:wordperch_playground/ui/faded_glass.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';
import 'package:wordperch_playground/ui/reading_tray.dart';
import 'package:wordperch_playground/ui/small_title.dart';
import 'package:wordperch_playground/ui/tones.dart';

import 'support/page_measure.dart';
import 'support/phone_tour.dart';

const _screen = Size(402, 874);
const _old = 'com.apple.speech.synthesis.voice';
const _voices = 'GET me/voice/agents';

Future<void> _open(PhoneTour tour) async {
  final book = await tour.session.catalog.book('test');
  await tour.show(ReadingPage(tour.session, book, null));
  await tour.settle(40);
}

Finder _button(String name) => find
    .byWidgetPredicate(
      (widget) =>
          widget is Tooltip && widget.message == name ||
          widget is Semantics && widget.properties.label == name,
    )
    .hitTestable();

Future<void> _bars(PhoneTour tour) async {
  if (_button('More').evaluate().isNotEmpty) return;
  await tour.tester.tapAt(const Offset(201, 437));
  await tour.settle();
}

Rect _title(WidgetTester tester) {
  final small = find
      .byType(SmallTitle)
      .evaluate()
      .singleWhere(
        (e) =>
            (ModalRoute.of(e)?.isCurrent ?? true) &&
            !e.findAncestorWidgetOfExactType<ExcludeSemantics>()!.excluding,
      );
  final words = tester.renderObject<RenderParagraph>(
    find.descendant(
      of: find.byElementPredicate((e) => e == small),
      matching: find.byType(RichText),
    ),
  );
  final length = words.text.toPlainText().length;
  return words
      .getBoxesForSelection(TextSelection(baseOffset: 0, extentOffset: length))
      .map((box) => box.toRect().shift(words.localToGlobal(Offset.zero)))
      .reduce((a, b) => a.expandToInclude(b));
}

int _glassUnderHalfFades(WidgetTester tester) {
  var found = 0;
  for (final glass in find.byType(GlassSurface).evaluate()) {
    var half = false;
    glass.visitAncestorElements((above) {
      if (above is RenderObjectElement) {
        final opacity = switch (above.renderObject) {
          RenderOpacity(:final opacity) => opacity,
          RenderAnimatedOpacity(:final opacity) => opacity.value,
          _ => 1.0,
        };
        half |= opacity > 0 && opacity < 1;
      }
      return !half;
    });
    if (half) found++;
  }
  return found;
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('A dimmed cover is dimmed inside its own shape', (tester) async {
    await PhoneTour.run(tester, screen: _screen, (tour) async {
      await tour.visit(['book', 'test']);
      final here = find.byWidgetPredicate((w) => w is BookCover && w.dimmed);
      await tester.scrollUntilVisible(
        here,
        200,
        scrollable: find.byType(Scrollable).last,
      );
      final dim = find.descendant(
        of: here,
        matching: find.byWidgetPredicate(
          (w) => w is Container && w.foregroundDecoration != null,
        ),
      );
      final shape =
          tester.widget<Container>(dim).foregroundDecoration! as BoxDecoration;
      expect(shape.color!.a, greaterThan(0));
      expect(shape.borderRadius, isNot(BorderRadius.zero));
      expect(tester.getSize(dim), tester.getSize(here));
    });
  });

  for (final (theme, light) in [
    ('night', false),
    ('graphite', false),
    ('sepia', true),
    ('paper', true),
  ]) {
    for (final look in ['DARK', 'PAPER']) {
      testWidgets('Panels over a $theme page follow it in $look', (
        tester,
      ) async {
        await PhoneTour.run(
          tester,
          screen: _screen,
          appearance: look,
          settings: {'reader.layout': 'scroll', 'reader.theme': theme},
          (tour) async {
            await _open(tour);
            void follows(String words) {
              final raised = Tones.of(
                tester.element(find.text(words).hitTestable().first),
              ).raised;
              expect(raised.computeLuminance() > .5, light, reason: words);
              expect(raised.a, 1, reason: words);
            }

            await tour.tap('More');
            await tour.tap('Display');
            final tray = find.byType(ReadingTray);
            follows('Page layout');
            expect(
              find.ancestor(of: tray, matching: find.byType(GlassSurface)),
              findsNothing,
            );
            await tester.binding.handlePopRoute();
            await tour.settle(20);

            await _bars(tour);
            await tour.tap('More');
            await tour.tap('X-Ray');
            follows('People');
            await tester.binding.handlePopRoute();
            await tour.settle(20);

            await _bars(tour);
            await tour.tap('Contents');
            follows('The last ferry');
            await tester.binding.handlePopRoute();
            await tour.settle(20);
          },
        );
      });
    }
  }

  testWidgets('A short book title is in the middle of the screen', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: _screen, (tour) async {
      await tour.visit(['book', 'test']);
      PageMeasure(tester).position!.jumpTo(420);
      await tour.settle();
      final title = _title(tester);
      expect(title.center.dx, closeTo(201, 1));
    });
  });

  testWidgets('A long book title is shortened clear of the buttons', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: _screen, state: 'long', (tour) async {
      await tour.visit(['book', 'test']);
      PageMeasure(tester).position!.jumpTo(420);
      await tour.settle();
      final title = _title(tester);
      final back = tester.getRect(_button('Back').last);
      final info = tester.getRect(find.byType(PhoneBookTools).hitTestable());
      expect(title.left - back.right, greaterThanOrEqualTo(12));
      expect(info.left - title.right, greaterThanOrEqualTo(12));
      expect(
        (title.left - back.right) - (info.left - title.right),
        closeTo(0, 1),
      );
    });
  });

  testWidgets(
    'A note field keeps its name for VoiceOver without a label on its edge',
    (tester) async {
      await PhoneTour.run(tester, screen: _screen, (tour) async {
        final draft = Annotation.fromJson(const {
          'id': 'draft',
          'bookId': 'test',
          'quote': 'The gate stood open.',
          'body': '',
          'href': 'chapter-1',
          'start': 0,
          'end': 10,
          'chapter': 1,
          'title': 'The River Gate',
        });
        await tour.show(AnnotationEditor(tour.session.notes, draft: draft));
        void named(String name) => expect(
          find.semantics.byPredicate(
            (node) =>
                node.label.split('\n').contains(name) &&
                node.getSemanticsData().flagsCollection.isTextField,
          ),
          findsOne,
          reason: name,
        );
        named('Thought');
        expect(find.text('Thought'), findsNothing);
        expect(
          tester.getCenter(find.text('New note').hitTestable()).dx,
          closeTo(201, 1),
        );

        await tour.tap('Reflection');
        named('Idea');
        named('Reason');
        final fields = find.byType(TextField).hitTestable();
        for (final (i, name) in ['Idea', 'Reason'].indexed) {
          expect(
            tester.getRect(find.text(name)).bottom,
            lessThan(tester.getRect(fields.at(i)).top),
            reason: name,
          );
        }
      });
    },
  );

  group('The four old voices', () {
    const installed = [
      (id: 'samantha', name: 'Samantha', language: 'en-US'),
      (id: '$_old.Fred', name: 'Fred', language: 'en-US'),
      (id: '$_old.Junior', name: 'Junior', language: 'en-US'),
      (id: '$_old.Kathy', name: 'Kathy', language: 'en-US'),
      (id: '$_old.Ralph', name: 'Ralph', language: 'en-US'),
    ];
    List<String> offered(String? chosen) => [
      for (final voice in offeredVoices(installed, chosen: chosen)) voice.name,
    ];

    test('are not offered', () {
      expect(offered(null), ['Samantha']);
      expect(offered('samantha'), ['Samantha']);
    });

    test('stay while one of them is chosen', () {
      expect(offered('$_old.Fred'), ['Samantha', 'Fred']);
      expect(offered('$_old.Ralph'), ['Samantha', 'Ralph']);
    });
  });

  group('Talk', () {
    final none = http.Response(jsonEncode({'agents': <Object>[]}), 200);
    final failed = http.Response('{}', 503);

    testWidgets('asks again after a failed answer, then opens', (tester) async {
      var failing = true;
      await PhoneTour.run(
        tester,
        screen: _screen,
        replies: {_voices: () => failing ? failed : null},
        (tour) async {
          await _open(tour);
          await tour.tap('More');
          expect(tour.labels, contains('Talk'));
          failing = false;
          await tour.tap('Talk');
          await tour.settle(20);
          expect(find.byType(LiveStage), findsOneWidget);
        },
      );
    });

    testWidgets('keeps its place in an open menu and then says why not', (
      tester,
    ) async {
      final reply = Completer<http.Response>();
      await PhoneTour.run(
        tester,
        screen: _screen,
        replies: {_voices: () => reply.future},
        (tour) async {
          await _open(tour);
          await tour.tap('More');
          final before = tour.labels;
          expect(before, contains('Talk'));
          reply.complete(none);
          await tour.settle();
          expect(tour.labels, before);
          await tour.tap('Talk');
          expect(find.byType(LiveStage), findsNothing);
          expect(
            find.textContaining('No voice agent is set up'),
            findsOneWidget,
          );
          await tour.settle(60);
          await _bars(tour);
          await tour.tap('More');
          expect(tour.labels, isNot(contains('Talk')));
        },
      );
    });

    testWidgets('gives up on a silent server after a moment', (tester) async {
      await PhoneTour.run(
        tester,
        screen: _screen,
        replies: {_voices: () => Completer<http.Response>().future},
        (tour) async {
          await _open(tour);
          await tour.tap('More');
          await tour.tap('Talk');
          expect(find.textContaining('reach your server'), findsNothing);
          await tour.settle(30);
          expect(find.textContaining('reach your server'), findsOneWidget);
        },
      );
    });
  });

  group('Glass', () {
    testWidgets('never sits under a half fade as the page bars leave', (
      tester,
    ) async {
      await PhoneTour.run(tester, screen: _screen, (tour) async {
        await _open(tour);
        await _bars(tour);
        await tester.tapAt(const Offset(201, 437));
        var fading = 0;
        for (var i = 0; i < 40; i++) {
          await tester.pump(const Duration(milliseconds: 16));
          expect(_glassUnderHalfFades(tester), 0);
          fading += tester
              .widgetList<FadedGlass>(find.byType(FadedGlass))
              .where((fade) => fade.shown > 0 && fade.shown < 1)
              .length;
        }
        expect(fading, greaterThan(0));
      });
    });

    testWidgets('never sits under a half fade as the Focus bars change', (
      tester,
    ) async {
      await PhoneTour.run(tester, screen: _screen, (tour) async {
        await _open(tour);
        await _bars(tour);
        await tour.tap('Reading mode');
        await tour.tap('Focus');
        await tour.settle(20);
        var fading = 0;
        for (var taps = 0; taps < 2; taps++) {
          await tester.tapAt(const Offset(201, 437));
          for (var i = 0; i < 40; i++) {
            await tester.pump(const Duration(milliseconds: 16));
            expect(_glassUnderHalfFades(tester), 0);
            fading += tester
                .widgetList<FadedGlass>(find.byType(FadedGlass))
                .where((fade) => fade.shown > 0 && fade.shown < 1)
                .length;
          }
        }
        expect(fading, greaterThan(0));
      });
    });

    testWidgets('fades by its own amount inside another fade', (tester) async {
      late double amount;
      await tester.pumpWidget(
        FadedGlass(
          .5,
          child: FadedGlass(
            .5,
            child: Builder(
              builder: (context) {
                amount = context
                    .dependOnInheritedWidgetOfExactType<GlassFade>()!
                    .amount;
                return const SizedBox();
              },
            ),
          ),
        ),
      );
      expect(amount, .25);
      expect(
        tester.widgetList<Opacity>(find.byType(Opacity)).map((o) => o.opacity),
        everyElement(1),
      );
    });
  });
}
