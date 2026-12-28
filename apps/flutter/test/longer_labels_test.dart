import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/chapter_name.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/reading_spot.dart';
import 'package:wordperch_playground/reader/resume_strip.dart';
import 'package:wordperch_playground/reader/wide/tabs.dart';

import 'support/page_measure.dart';
import 'support/phone_tour.dart';

const _languages = {
  'English': Locale('en'),
  'the pseudo-locale': Locale('en', 'XA'),
};
const _phone = Size(402, 874);
const _tablets = {
  'an upright tablet': Size(834, 1194),
  'a tablet on its side': Size(1194, 834),
};

({Set<String> seen, Set<String> cut}) _labels(WidgetTester tester, Finder at) {
  final seen = <String>{}, cut = <String>{};
  void visit(Element element) {
    if (hidden(element)) return;
    if (element.renderObject case final RenderParagraph drawn
        when element is RenderObjectElement) {
      final said = drawn.text.toPlainText().trim();
      if (said.isNotEmpty && said.runes.first < 0xe000) {
        seen.add(said);
        if (drawn.didExceedMaxLines) cut.add(said);
      }
    }
    element.visitChildren(visit);
  }

  at.evaluate().toList().forEach(visit);
  return (seen: seen, cut: cut);
}

void _inEach(
  String what,
  Size screen,
  Future<void> Function(PhoneTour tour, bool longer) body, {
  List<String> path = const [],
}) {
  for (final MapEntry(key: name, value: language) in _languages.entries) {
    testWidgets('$what is whole in $name', (tester) async {
      tester.platformDispatcher.localesTestValue = [language];
      addTearDown(tester.platformDispatcher.clearLocalesTestValue);
      await PhoneTour.run(
        tester,
        screen: screen,
        path: path,
        settings: {'ui.language': 'device'},
        (tour) => body(tour, language.countryCode != null),
      );
    });
  }
}

void _whole(({Set<String> seen, Set<String> cut}) labels, bool longer) {
  final marked = labels.seen.where((said) => said.contains('⟦'));
  expect(marked, longer ? isNotEmpty : isEmpty);
  expect(labels.cut, isEmpty, reason: labels.cut.join('\n'));
}

String _mode(ReaderStrings words, ReadingWay way) => switch (way) {
  ReadingWay.page => words.settingsPage,
  ReadingWay.focus => words.settingsFocus,
  ReadingWay.listen => words.settingsListen,
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final way in ReadingWay.values) {
    _inEach('the resume pill for ${way.name}', _phone, (tour, longer) async {
      tour.session.readingSpot.value = ReadingSpot(
        tour.book,
        way,
        12,
        41,
        here: true,
        chapterTitle: 'Chapter 12',
        wpm: way == ReadingWay.focus ? 320 : null,
      );
      await tour.settle();
      tour.session.resumeShown.value = null;
      await tour.settle();
      final pill = _labels(tour.tester, find.byType(ResumeStrip));
      expect(pill.seen, contains(_mode(tour.context.words, way)));
      expect(pill.seen, contains(shortChapter(tour.context.words, 12, null)));
      _whole(pill, longer);
    });
  }

  for (final MapEntry(key: name, value: screen) in _tablets.entries) {
    _inEach('the sidebar on $name', screen, (tour, longer) async {
      final words = tour.context.words;
      _whole(_labels(tour.tester, find.byType(WideTabs)), longer);
      if (screen.width < screen.height) return;
      await tour.tap(words.wideMenuShow);
      await tour.settle();
      final labels = _labels(tour.tester, find.byType(WideMenu));
      expect(labels.seen.length, greaterThan(4));
      _whole(labels, longer);
      await tour.tap(words.wideMenuHide);
      await tour.settle();
    });
  }

  _inEach('the server page', const Size(402, 3200), path: const ['admin'], (
    tour,
    longer,
  ) async {
    final labels = _labels(tour.tester, find.byType(Navigator).first);
    _whole(labels, longer);
  });
}
