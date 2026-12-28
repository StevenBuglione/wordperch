import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/plays_here.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/listening/heard_cover.dart';
import 'package:wordperch_playground/reader/listening/heard_page.dart';
import 'package:wordperch_playground/reader/tv/heard_picture.dart';

import 'support/audiobook.dart';
import 'support/phone_tour.dart';
import 'support/recording.dart';
import 'support/tv_sofa.dart';

const _phone = Size(402, 874), _web = Size(1440, 900);
const _names = ['The Ticket Office', 'Fog on the Quay', null, 'Low Tide'];

Recording _recording() => Recording(
  names: _names,
  chapterHere: 2,
  leftInBook: const Duration(hours: 6, minutes: 24),
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  const updated = 'Just updated. Getting it ready…';
  for (final size in const [_phone, _web, Size(874, 402)]) {
    testWidgets(
      'the page says that an update is being read at $size',
      (tester) => PhoneTour.run(tester, screen: size, (tour) async {
        final book = _recording()..playing = true;
        await tour.show(HeardPage(tour.session, book, close: () {}));
        expect(find.text(updated), findsNothing);
        List<Rect> places() => [
          for (final one in [
            find.byType(HeardCover),
            find.text('The Night Ferry').last,
            find.text('Mara Ellison · Read by Jonah Reed'),
            find.bySemanticsLabel('Pause'),
          ])
            tester.getRect(one),
        ];
        final before = places();
        book.renew(on: true);
        await tour.settle();
        expect(find.text(updated).hitTestable(), findsOneWidget);
        expect(find.text('Try again'), findsNothing);
        expect(places(), before, reason: 'nothing jumps');
        final line = tester.renderObject<RenderParagraph>(
          find.descendant(
            of: find.text(updated),
            matching: find.byType(RichText),
          ),
        );
        expect(line.didExceedMaxLines, isFalse);
        book.renew(on: false);
        await tour.settle();
        expect(find.text(updated), findsNothing);
      }),
    );
  }

  testWidgets(
    'the player says once which chapters cannot play here',
    (tester) => PhoneTour.run(tester, screen: _phone, (tour) async {
      addTearDown(() => unheardFormats.value = const {});
      unheardFormats.value = {'ogg'};
      final server = AudiobookServer()
        ..parts = [
          {...file(1000, 60000), 'mediaType': 'audio/ogg'},
          file(2000, 40000),
        ]
        ..leftOut = 1;
      final (book, _) = await openRecording(server);
      const said = '2 chapters can’t play on this device.';
      final session = tour.session;
      Future<void> look() async {
        await tour.show(HeardPage(session, book, close: () {}));
        await tour.settle();
      }

      await look();
      expect(find.text(said), findsOne);
      await tester.pump(const Duration(seconds: 10));
      await tour.settle();
      await look();
      expect(find.text(said), findsNothing);
      await tour.tap('Chapters');
      await tour.settle();
      expect(find.text('Can’t play here'), findsExactly(2));
      expect(
        find.text('$said One file can’t be played, so it’s left out.'),
        findsOne,
      );
      book.dispose();
    }),
  );

  for (final (device, size) in const [('phone', _phone), ('web', _web)]) {
    testWidgets(
      'the page plays, moves and closes on $device',
      (tester) => PhoneTour.run(tester, screen: size, (tour) async {
        final book = _recording();
        var closed = 0;
        await tour.show(HeardPage(tour.session, book, close: () => closed++));
        expect(find.text('The Night Ferry'), findsWidgets);
        expect(find.text('Mara Ellison · Read by Jonah Reed'), findsOneWidget);
        expect(find.text('6 h 24 min left in the book'), findsOneWidget);
        await tour.tap('Play');
        expect(book.playing, isTrue);
        await tour.tap('Forward 30 seconds');
        await tour.tap('Back 15 seconds');
        expect(book.asked, [1, -1]);
        await tour.tap('Chapters');
        await tour.settle();
        expect(find.text('Part 3 of 4'), findsWidgets);
        expect(find.text('33 min'), findsOneWidget);
        expect(
          find.bySemanticsLabel(RegExp('Fog on the Quay, .*33 min')),
          findsOneWidget,
        );
        await tester.tap(find.textContaining('Low Tide').last);
        await tour.settle();
        expect(book.chapterHere, 3);
        await tour.tap('Close book');
        expect(closed, 1);
      }),
    );
  }

  testWidgets(
    'a recording without chapters offers none',
    (tester) => PhoneTour.run(tester, screen: _phone, (tour) async {
      final book = Recording(length: null);
      await tour.show(HeardPage(tour.session, book, close: () {}));
      expect(find.bySemanticsLabel('Chapters'), findsNothing);
      expect(find.byType(Slider), findsNothing);
      expect(find.textContaining('left in the book'), findsNothing);
    }),
  );

  for (final size in const [
    _phone,
    Size(874, 402),
    Size(834, 1194),
    Size(1194, 834),
    _web,
  ]) {
    testWidgets(
      'a square cover stays square at ${size.width} by ${size.height}',
      (tester) => PhoneTour.run(tester, screen: size, (tour) async {
        final jacket = await tester.runAsync(() async {
          final recorder = ui.PictureRecorder();
          Canvas(recorder).drawColor(const Color(0xff884422), BlendMode.src);
          final picture = await recorder.endRecording().toImage(300, 300);
          final data = await picture.toByteData(format: ui.ImageByteFormat.png);
          return data!.buffer.asUint8List();
        });
        final book = Recording(jacket: jacket);
        await tour.show(HeardPage(tour.session, book, close: () {}));
        for (var i = 0; i < 20; i++) {
          await tester.runAsync(
            () => Future<void>.delayed(const Duration(milliseconds: 20)),
          );
          await tester.pump(const Duration(milliseconds: 50));
        }
        final cover = tester.getSize(
          find.descendant(
            of: find.byType(HeardCover),
            matching: find.byType(CoverImage),
          ),
        );
        expect(cover.width, closeTo(cover.height, .5));
        expect(cover.width, greaterThan(150));
      }),
    );
  }

  testWidgets(
    'large text keeps the whole chapter and the reader',
    (tester) => PhoneTour.run(tester, screen: _phone, (tour) async {
      tester.platformDispatcher.textScaleFactorTestValue = 2;
      addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
      final book = _recording()..chapterHere = 1;
      await tour.show(HeardPage(tour.session, book, close: () {}));
      for (final words in [
        'Fog on the Quay',
        'Mara Ellison · Read by Jonah Reed',
      ]) {
        final line = tester.renderObject<RenderParagraph>(
          find.descendant(
            of: find.text(words),
            matching: find.byType(RichText),
          ),
        );
        expect(line.didExceedMaxLines, isFalse, reason: words);
      }
      expect(
        tester.getBottomLeft(find.bySemanticsLabel('Play')).dy,
        lessThan(_phone.height - 80),
      );
    }),
  );

  Future<void> tv(
    WidgetTester tester,
    Future<void> Function(TvSofa sofa, Recording book, int Function() closed)
    body, {
    Recording? book,
  }) => TvSofa.run(tester, (sofa) async {
    final heard = (book ?? _recording())..playing = true;
    var closed = 0;
    await sofa.tour.show(HeardPage(sofa.session, heard, close: () => closed++));
    await body(sofa, heard, () => closed);
  });

  Size cover(WidgetTester tester) => tester.getSize(
    find
        .descendant(
          of: find.byType(TvHeardPicture),
          matching: find.byType(FittedBox),
        )
        .first,
  );

  testWidgets(
    'a TV says so too',
    (tester) => tv(tester, (sofa, book, closed) async {
      final title = tester.getRect(find.text('The Night Ferry').last);
      final large = tester.getRect(find.byType(HeardCover).first);
      book.renew(on: true);
      await sofa.tour.settle();
      expect(find.text(updated), findsOneWidget);
      expect(tester.getRect(find.text('The Night Ferry').last), title);
      expect(tester.getRect(find.byType(HeardCover).first), large);
    }),
  );

  testWidgets(
    'the remote pauses, steps along the chapter and plays from there',
    (tester) => tv(tester, (sofa, book, closed) async {
      final large = cover(tester);
      expect(find.textContaining('Part ends at'), findsOneWidget);
      await sofa.press(LogicalKeyboardKey.arrowRight);
      expect(book.asked, [1]);
      await sofa.press(LogicalKeyboardKey.select);
      await sofa.tour.settle();
      expect(book.playing, isFalse);
      expect(cover(tester).height, lessThan(large.height * .8));
      for (final name in ['Info', 'Chapters', 'More']) {
        expect(find.text(name), findsOneWidget);
      }
      await sofa.press(LogicalKeyboardKey.arrowRight, 4);
      expect(find.text('Listen from here'), findsOneWidget);
      await sofa.press(LogicalKeyboardKey.select);
      expect(book.asked.last, closeTo(52 / 120, .001));
      expect(book.playing, isTrue);
      expect(closed(), 0);
    }),
  );

  testWidgets(
    'Info tells only what is known and More closes the book',
    (tester) => tv(tester, (sofa, book, closed) async {
      await sofa.press(LogicalKeyboardKey.select);
      await sofa.tour.settle();
      await sofa.press(LogicalKeyboardKey.arrowDown);
      await sofa.tour.settle();
      expect(find.text('Mara Ellison  ·  Read by Jonah Reed'), findsOneWidget);
      await sofa.press(LogicalKeyboardKey.arrowRight, 2);
      await sofa.press(LogicalKeyboardKey.arrowDown);
      expect(find.text('Previous chapter'), findsOneWidget);
      expect(find.text('Next chapter'), findsOneWidget);
      await sofa.press(LogicalKeyboardKey.arrowRight, 2);
      await sofa.press(LogicalKeyboardKey.select);
      expect(closed(), 1);
    }),
  );

  testWidgets(
    'the time the chapter ends follows the speed',
    (tester) => tv(tester, (sofa, book, closed) async {
      String ends() =>
          tester.widget<Text>(find.textContaining('Part ends at')).data!;
      final before = ends();
      expect(find.textContaining('18 min left'), findsOneWidget);
      book.chooseRate(3);
      await sofa.tour.settle(3);
      expect(find.textContaining('6 min left'), findsOneWidget);
      expect(ends(), isNot(before));
    }),
  );

  for (final (language, name, said) in const [
    ('en', null, 'Position in this part'),
    ('en', 'Fog on the Quay', 'Chapter position'),
    ('es', null, 'Posición en esta parte'),
    ('es', 'Niebla en el muelle', 'Posición en el capítulo'),
  ]) {
    testWidgets(
      'the time bar is read out for ${name ?? 'an untitled file'} in $language',
      (tester) => PhoneTour.run(tester, screen: _phone, (tour) async {
        final book = Recording(names: [null, name, null], chapterHere: 1);
        await tour.show(HeardPage(tour.session, book, close: () {}));
        StyleScope.of(tour.context)!.change((it) => it.setLanguage(language));
        await tour.settle();
        expect(find.bySemanticsLabel(RegExp(said)), findsOneWidget);
      }),
    );
  }

  for (final (name, left, ends, start) in const [
    (
      null,
      '18 min left in this part',
      'Part ends at',
      'From the start of this part',
    ),
    (
      'Fog on the Quay',
      '18 min left in chapter',
      'Chapter ends at',
      'From the start of the chapter',
    ),
  ]) {
    testWidgets(
      'a TV calls ${name ?? 'a file without a title'} what it is',
      (tester) => tv(
        tester,
        book: Recording(names: [null, name, null], chapterHere: 1),
        (sofa, book, closed) async {
          expect(find.textContaining(left), findsOneWidget);
          expect(find.textContaining(ends), findsOneWidget);
          await sofa.press(LogicalKeyboardKey.select);
          await sofa.press(LogicalKeyboardKey.arrowDown, 2);
          expect(find.text(start), findsOneWidget);
        },
      ),
    );
  }

  testWidgets('with less motion the cover only changes', (tester) async {
    tester.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(tester.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await tv(tester, (sofa, book, closed) async {
      final large = cover(tester);
      await tester.sendKeyEvent(LogicalKeyboardKey.select);
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 1));
      final now = cover(tester);
      expect(now.height, lessThan(large.height * .8));
      await sofa.tour.settle();
      expect(cover(tester), now);
    });
  });
}
