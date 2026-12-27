import 'dart:math' as math;

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/menu_drop.dart';
import 'package:wordperch_playground/ui/motion.dart';
import 'package:wordperch_playground/ui/tokens.dart';
import 'package:wordperch_playground/ui/tones.dart';
import 'package:wordperch_playground/ui/typography.dart';

import 'support/glass_places.dart';
import 'support/hint_ink.dart';
import 'support/page_look.dart';
import 'support/page_measure.dart';
import 'support/phone_pages.dart';
import 'support/phone_tour.dart';
import 'support/plain_titles.dart';
import 'support/steady_binding.dart';

final _corners = {
  UiCorner.small,
  UiCorner.cell,
  UiCorner.card,
  UiCorner.lifted,
  UiCorner.group,
  UiCorner.menu,
  UiCorner.sheet,
  UiCorner.fullSheet,
  MenuDrop.corner,
  UiCorner.floating,
};

const _drawnWords = {
  'lib/reader/focus/word.dart': 'one word fills the page',
  'lib/reader/focus/chapter_turn.dart': 'the last word of a chapter',
  'lib/reader/themes/controls.dart': 'letters that show a size',
  'lib/reader/themes/tiles.dart': 'letters that show a theme',
  'lib/reader/page_display.dart': 'letters that show a size',
  'lib/reader/page_typography.dart': 'words in the size being chosen',
  'lib/reader/typefaces.dart': 'words in the font being chosen',
  'lib/reader/lock/password_entry.dart': 'digits as large as their keys',
  'lib/reader/composer/chips.dart': 'a quotation mark',
  'lib/reader/front/author_hero.dart':
      'a name set as large as the page it opens',
  'lib/reader/front/letter_rail.dart': 'letters as large as their steps',
  'lib/reader/primary_bar.dart': 'a letter as large as its circle',
  'lib/reader/note_list.dart': 'a title on a small cover',
  'lib/reader/test_me/line_scene.dart': 'one line of the book is the page',
  'lib/reader/test_me/names.dart': 'three names as large as the line',
  'lib/ui/stage/ties.dart': 'a drawing sized to fill its frame',
};

const _passages = {
  'lib/reader/notes/passage_review.dart',
  'lib/reader/notes/passage_picker.dart',
  'lib/reader/notes/proposal/page.dart',
  'lib/reader/notes/writing.dart',
  'lib/reader/note_handoff.dart',
  'lib/reader/note_history.dart',
  'lib/reader/note_list.dart',
};

final _notesPages = RegExp(
  r'^lib/(reader/(notebook|notes)/|reader/note_|ui/notebook/)',
);

bool _namedInBookLetters(Look look) =>
    look.kind == 'words' &&
    look.value.endsWith(' book') &&
    _notesPages.hasMatch(look.owner) &&
    !_passages.contains(look.owner.split(':').first);

const _drawnCorners = {
  'lib/reader/artwork.dart': 'a cover',
  'lib/reader/adding/batch.dart': 'a cover',
  'lib/reader/admin/match_cover.dart': 'a cover',
  'lib/reader/cover_press.dart': 'a cover',
  'lib/reader/chats/cover.dart': 'a cover',
  'lib/reader/front/seated_cover.dart': 'a cover',
  'lib/reader/cover_wall.dart': 'a cover',
  'lib/reader/note_list.dart': 'a cover',
  'lib/reader/notebook/page_cover.dart': 'a cover',
  'lib/reader/search_groups.dart': 'a cover',
  'lib/reader/music/cover.dart': 'an album cover',
  'lib/reader/music/rows.dart': 'an album cover',
  'lib/reader/intelligence/provider_tile.dart': 'an icon',
  'lib/reader/lock/mark.dart': 'an icon',
  'lib/reader/market/parts.dart': 'an icon',
  'lib/reader/activity_page.dart': 'a control Apple draws',
  'lib/ui/actions.dart': 'a round button',
};

const _reds = {'ffcf6679', 'ffff453a', 'ffb3261e', 'ffff0000', 'ffc0271f'};

bool _drawn(Map<String, String> places, Look look) =>
    places.containsKey(look.owner.split(':').first);

Iterable<String> _strays(List<Look> looks) sync* {
  final sizes = {for (final size in PhoneText.values) size.size};
  for (final look in looks) {
    final amount = double.tryParse(look.value.split(' ').first) ?? 0;
    final wrong = switch (look.kind) {
      'words' => !sizes.contains(amount) && !_drawn(_drawnWords, look),
      'corner' => !_corners.contains(amount) && !_drawn(_drawnCorners, look),
      'ink' || 'fill' => _reds.contains(look.value),
      _ => false,
    };
    if (wrong || _namedInBookLetters(look)) {
      yield '${look.kind} ${look.value} at ${look.owner} “${look.what}”';
    }
  }
  final starts = [
    for (final look in looks)
      if (look.kind == 'words' &&
          !_drawn(_drawnWords, look) &&
          look.place.left > 0 &&
          look.place.left < 26)
        look,
  ];
  if (starts.isEmpty) return;
  final first = starts.reduce((a, b) => b.place.left < a.place.left ? b : a);
  final edge = first.place.left.round();
  if (edge != UiEdge.page && edge != UiEdge.group) {
    yield 'words start at $edge at ${first.owner} “${first.what}”';
  }
}

void main() {
  SteadyTestBinding.ensureInitialized();
  setUpAll(PhoneTour.loadFonts);

  group('Sizes, corners, reds, edges, hints, glass and headings are right', () {
    for (final page in phonePages) {
      testWidgets(page.name, (tester) async {
        final semantics = tester.ensureSemantics();
        var hints = 0;
        Future<void> visit(
          Future<void> Function(PhoneTour tour) body, {
          String appearance = 'DARK',
        }) => PhoneTour.run(
          tester,
          (tour) async {
            await page.open(tour);
            hints = await checkHints(tour, page.name);
            await body(tour);
          },
          screen: const Size(402, 874),
          appearance: appearance,
          state: page.state,
          signedOut: page.signedOut,
          welcomed: page.welcomed,
          path: page.path,
          layout: page.layout,
          replies: page.replies,
          music: page.sampleMusic,
        );

        await visit((tour) async {
          final strays = {
            ..._strays(PageLook(tester).found),
            ...misplacedGlass(tester),
            ...plainTitles(tester),
          };
          final position = PageMeasure(tester).position;
          for (var i = 0; i < 8 && position != null; i++) {
            if (!position.maxScrollExtent.isFinite) break;
            if (position.pixels >= position.maxScrollExtent) break;
            position.jumpTo(
              math.min(position.pixels + 600, position.maxScrollExtent),
            );
            await tour.settle(3);
            strays.addAll(_strays(PageLook(tester).found));
            strays.addAll(misplacedGlass(tester));
            strays.addAll(plainTitles(tester));
          }
          expect(strays, isEmpty, reason: strays.join('\n'));
        });
        if (hints > 0) await visit((_) async {}, appearance: 'PAPER');
        semantics.dispose();
      });
    }
  });

  test('A phone moves in one of six lengths', () {
    for (var ms = UiMotion.phone.first; ms < UiMotion.phone.last; ms++) {
      expect(UiMotion.phone, contains(phoneMotion(ms)));
    }
    expect(phoneMotion(245), 260);
    expect(phoneMotion(60), 60);
    expect(phoneMotion(1500), 1500);
  });

  testWidgets('A tablet moves like a phone', (tester) async {
    for (final (size, length) in [
      (const Size(402, 874), 260),
      (const Size(1180, 820), 260),
    ]) {
      late Duration found;
      await tester.pumpWidget(
        MediaQuery(
          data: MediaQueryData(size: size),
          child: Builder(
            builder: (context) {
              found = motion(context, 245);
              return const SizedBox();
            },
          ),
        ),
      );
      expect(found.inMilliseconds, length);
    }
  });

  testWidgets('A book title is as wide on paper as on black', (tester) async {
    final widths = <double>[];
    for (final tones in [Tones.phoneDark, Tones.paper]) {
      await tester.pumpWidget(
        MaterialApp(
          home: MediaQuery(
            data: const MediaQueryData(size: Size(402, 874)),
            child: ToneScope(
              tones,
              child: Center(child: text('The missing bridge', 28, book: true)),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      widths.add(tester.getSize(find.text('The missing bridge')).width);
    }
    expect(widths.first, greaterThan(0));
    expect(widths.last, widths.first);
  });

  test('Danger reads as red on black and on paper', () {
    expect(Tones.phoneDark.danger, isNot(Tones.paper.danger));
    expect(Tones.contrast.danger, Tones.contrast.ink);
  });
}
