import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart' show Icons;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/contents/names.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/reader/tv/two_places.dart';

import 'support/couch.dart';
import 'support/phone_tour.dart';
import 'support/tv_line.dart';
import 'support/tv_sofa.dart';

const right = LogicalKeyboardKey.arrowRight;
const w = ReaderStrings('en');

class Home {
  String? href;
  int offset = 0, revision = 0, at = 0;
  String by = 'TV';
  bool online = true, losesReplies = false;
  int ahead = 0;
  int saves = 0;
  int? began;

  int now() => DateTime.now().millisecondsSinceEpoch ~/ 1000 + ahead;

  void phone(String chapter, int place, {int ago = 0}) {
    href = chapter;
    offset = place;
    revision++;
    at = now() - ago;
    by = 'Kitchen phone';
  }

  Json get _place => {
    'href': href,
    'offset': offset,
    'revision': revision,
    'savedBy': by,
    'savedAt': at,
  };

  http.Response _json(Object body) => http.Response(
    jsonEncode(body),
    200,
    headers: {
      'content-type': 'application/json',
      if (began case final began?) 'wordperch-reading-began': '$began',
    },
  );

  http.Response? answer(http.BaseRequest request) {
    if (!online) throw http.ClientException('no network');
    if (!request.url.path.endsWith('/progress')) return null;
    if (request.method == 'GET') {
      return href == null ? http.Response('', 204) : _json(_place);
    }
    final wanted = jsonDecode((request as http.Request).body) as Json;
    final known = int.parse(request.headers['WordPerch-Reading-Began'] ?? '-1');
    final fits =
        href == null ||
        wanted['expectedRevision'] == revision && known >= (began ?? -1);
    if (fits) {
      href = wanted['href'] as String;
      offset = wanted['offset'] as int;
      revision++;
      at = now();
      by = 'TV';
      saves++;
    }
    if (losesReplies) throw http.ClientException('reply lost');
    return _json({'saved': fits, 'checkpoint': _place});
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  void sofa(
    String name,
    Future<void> Function(TvSofa sofa, Home home, ReadingSession r) body,
  ) => testWidgets(name, (tester) async {
    final home = Home();
    await TvSofa.run(tester, (sofa) async {
      await sofa.open();
      sofa.controls.setTextSize(2);
      await sofa.tour.settle();
      await body(sofa, home, sofa.controls.r);
    }, replies: {'*': home.answer});
  });

  Future<void> pass(TvSofa sofa, int seconds) async {
    for (var i = 0; i < seconds; i++) {
      await sofa.tester.pump(const Duration(seconds: 1));
    }
    await sofa.tour.settle();
  }

  void app(TvSofa sofa, List<AppLifecycleState> states) =>
      states.forEach(sofa.tester.binding.handleAppLifecycleStateChanged);

  const asleep = [
    AppLifecycleState.inactive,
    AppLifecycleState.hidden,
    AppLifecycleState.paused,
  ];
  const awake = [
    AppLifecycleState.hidden,
    AppLifecycleState.inactive,
    AppLifecycleState.resumed,
  ];

  Future<void> reopen(TvSofa sofa) async {
    await sofa.tester.binding.handlePopRoute();
    await sofa.tour.settle();
    expect(sofa.session.onTv.value, isNull);
    await sofa.open();
  }

  sofa('the Home key right after a page turn keeps the page', (
    sofa,
    home,
    r,
  ) async {
    await sofa.tester.sendKeyEvent(right);
    await sofa.tour.settle(3);
    expect(r.offset, greaterThan(0));
    app(sofa, asleep);
    await sofa.tour.settle(3);
    expect((home.href, home.offset), (r.href, r.offset));
    app(sofa, awake);
  });

  for (final (name, chapter, place) in [
    ('further on', 1, 40),
    ('back', 0, 0),
  ]) {
    sofa('a TV that slept wakes up where the phone went $name', (
      sofa,
      home,
      r,
    ) async {
      await sofa.press(right, 3);
      await pass(sofa, 3);
      expect(home.offset, r.offset);
      app(sofa, asleep);
      await sofa.tour.settle(3);
      final there = r.edition.chapters[chapter];
      home.phone(there, place);
      app(sofa, awake);
      await sofa.tour.settle();
      expect((r.href, r.offset), (there, place));
      expect(find.byType(TwoPlaces), findsNothing);
      expect(
        find.text(
          w.tvPlaceFollowedNamed(
            BookNames(r, w).chapterAt(chapter, place),
            'Kitchen phone',
          ),
        ),
        findsOneWidget,
      );
      expect(home.by, 'Kitchen phone');
      await pass(sofa, 5);
    });
  }

  Future<int> bothMoved(TvSofa sofa, Home home, ReadingSession r) async {
    await sofa.press(right, 4);
    await pass(sofa, 3);
    home.phone(r.edition.chapters[1], 30, ago: 360);
    await sofa.tester.sendKeyEvent(right);
    await pass(sofa, 2);
    expect(find.byType(TwoPlaces), findsOneWidget);
    expect((home.by, home.offset), ('Kitchen phone', 30));
    return r.offset;
  }

  sofa('both moved: the TV asks, and staying keeps its place', (
    sofa,
    home,
    r,
  ) async {
    final here = await bothMoved(sofa, home, r);
    expect(find.text('Kitchen phone is in chapter 2'), findsOneWidget);
    for (final fact in ['The House on the Far Bank', '6 min ago']) {
      expect(
        find.descendant(
          of: find.byType(TwoPlaces),
          matching: find.textContaining(fact),
        ),
        findsOneWidget,
      );
    }
    expect(
      find.descendant(
        of: find.byType(TwoPlaces),
        matching: find.byIcon(Icons.phone_iphone),
      ),
      findsOneWidget,
    );
    expect(Couch(sofa.tester).lit, [w.readerChromeGoThere]);
    await sofa.press(right);
    await sofa.press(LogicalKeyboardKey.select);
    await pass(sofa, 2);
    expect(find.byType(TwoPlaces), findsNothing);
    expect((home.by, home.offset), ('TV', here));
  });

  sofa('both moved: Back stays here', (sofa, home, r) async {
    final here = await bothMoved(sofa, home, r);
    await sofa.tester.binding.handlePopRoute();
    await pass(sofa, 2);
    expect(find.byType(TwoPlaces), findsNothing);
    expect(sofa.session.onTv.value, isNotNull);
    expect((home.by, home.offset), ('TV', here));
  });

  sofa('Back soon after going there returns to where the TV was', (
    sofa,
    home,
    r,
  ) async {
    final from = (r.href, await bothMoved(sofa, home, r));
    await sofa.press(LogicalKeyboardKey.select);
    await pass(sofa, 2);
    expect((r.href, r.offset), (home.href, 30));
    expect(home.by, 'Kitchen phone');
    expect(find.text(w.tvPlaceBackReturns), findsOneWidget);
    await sofa.tester.binding.handlePopRoute();
    await pass(sofa, 3);
    expect((r.href, r.offset), from);
    expect((home.by, home.href, home.offset), ('TV', from.$1, from.$2));
  });

  sofa('later on Back leaves the book at the phone\'s place', (
    sofa,
    home,
    r,
  ) async {
    await bothMoved(sofa, home, r);
    await sofa.press(LogicalKeyboardKey.select);
    await pass(sofa, 11);
    await sofa.tester.binding.handlePopRoute();
    await sofa.tour.settle();
    expect(sofa.session.onTv.value, isNull);
    expect((home.by, home.offset), ('Kitchen phone', 30));
  });

  sofa('without an answer both places stay until the reader goes on', (
    sofa,
    home,
    r,
  ) async {
    final here = await bothMoved(sofa, home, r);
    await pass(sofa, 21);
    expect(find.byType(TwoPlaces), findsNothing);
    await pass(sofa, 65);
    expect(find.byType(TwoPlaces), findsNothing);
    expect((home.by, home.offset), ('Kitchen phone', 30));
    expect(r.offset, here);
    await sofa.press(right);
    await pass(sofa, 3);
    expect(find.byType(TwoPlaces), findsNothing);
    expect(r.offset, greaterThan(here));
    expect((home.by, home.href, home.offset), ('TV', r.href, r.offset));
  });

  sofa('a book started again: reading on never brings the old place back', (
    sofa,
    home,
    r,
  ) async {
    home.began = 0;
    await sofa.press(right, 4);
    await pass(sofa, 3);
    home.phone(r.edition.chapters[0], 0);
    home.began = home.revision;
    await sofa.tester.sendKeyEvent(right);
    await pass(sofa, 2);
    expect(find.text(w.placeBegun), findsOneWidget);
    await pass(sofa, 21);
    expect(find.byType(TwoPlaces), findsNothing);
    await sofa.press(right);
    await pass(sofa, 35);
    expect((home.by, home.offset), ('Kitchen phone', 0));
    expect(r.offset, greaterThan(0));
  });

  testWidgets('Play on the phone goes on here while the TV still asks', (
    tester,
  ) async {
    final home = Home(), line = TvLine();
    await TvSofa.run(tester, (sofa) async {
      await sofa.open();
      sofa.controls.setMode(ReadingWay.focus);
      await sofa.tour.settle();
      final r = sofa.controls.r;
      sofa.controls.play();
      await pass(sofa, 12);
      home.phone(r.edition.chapters[1], 30);
      for (var i = 0; i < 31 && !r.openOver.asking.value; i++) {
        await tester.pump(const Duration(seconds: 1));
      }
      await sofa.tour.settle();
      expect(find.byType(TwoPlaces), findsOneWidget);
      expect(r.playing, isFalse);
      line.say('play');
      await pass(sofa, 2);
      expect(find.byType(TwoPlaces), findsNothing);
      expect(r.playing, isTrue);
      expect(r.href, r.edition.chapters.first);
      sofa.controls.pause();
      await sofa.tour.settle();
    }, replies: {...line.replies(const {}), '*': home.answer});
  });

  sofa('a lost connection: the place goes out when it is back', (
    sofa,
    home,
    r,
  ) async {
    home.online = false;
    await sofa.press(right, 2);
    await pass(sofa, 8);
    expect(home.saves, 0);
    home.online = true;
    await pass(sofa, 7);
    expect((home.href, home.offset), (r.href, r.offset));
    expect(await r.unsent, isFalse);
  });

  sofa('a reply that got lost is not another device', (sofa, home, r) async {
    home.losesReplies = true;
    await sofa.press(right, 2);
    await pass(sofa, 3);
    expect(home.saves, 1);
    home.losesReplies = false;
    await sofa.press(right);
    await pass(sofa, 9);
    expect(find.byType(TwoPlaces), findsNothing);
    expect((home.href, home.offset), (r.href, r.offset));
  });

  sofa('leaving without a connection keeps the place, also with a slow clock', (
    sofa,
    home,
    r,
  ) async {
    home.ahead = 231;
    await sofa.press(right);
    await pass(sofa, 3);
    home.online = false;
    await sofa.press(right, 2);
    await pass(sofa, 3);
    final here = r.offset;
    expect(home.offset, lessThan(here));
    await sofa.tester.binding.handlePopRoute();
    await sofa.tour.settle();
    expect(sofa.session.onTv.value, isNull);
    home.online = true;
    await sofa.open();
    expect(sofa.controls.r.offset, here);
    await pass(sofa, 31);
    expect(home.offset, here);
  });

  sofa('what waited goes out by itself, also with the book closed', (
    sofa,
    home,
    r,
  ) async {
    home.online = false;
    await sofa.press(right, 2);
    final here = r.offset;
    await sofa.tester.binding.handlePopRoute();
    await sofa.tour.settle();
    home.online = true;
    await pass(sofa, 61);
    expect(home.offset, here);
  });

  sofa('a phone that read later wins over what waited', (sofa, home, r) async {
    home.online = false;
    await sofa.press(right, 3);
    await sofa.tester.binding.handlePopRoute();
    await sofa.tour.settle();
    home
      ..online = true
      ..phone(r.edition.chapters[1], 30, ago: -60);
    await sofa.open();
    expect(sofa.controls.r.href, home.href);
    expect(sofa.controls.r.offset, 30);
    await pass(sofa, 31);
    expect(home.by, 'Kitchen phone');
  });

  sofa('opening again continues where the TV was', (sofa, home, r) async {
    await sofa.press(right, 2);
    final here = r.offset;
    await reopen(sofa);
    expect(sofa.controls.r.offset, here);
    expect(home.offset, here);
  });
}
