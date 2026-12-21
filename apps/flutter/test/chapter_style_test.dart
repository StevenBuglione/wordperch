import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/notes.dart';
import 'package:wordperch_playground/domain/text_anchor.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/chapter_style.dart';
import 'package:wordperch_playground/reader/page_layout.dart';
import 'package:wordperch_playground/reader/passage_lift.dart';

void main() {
  const base = TextStyle(fontSize: 20, height: 1.35);
  final source = 'Title\n\nEpigraph\n\n${'The light 📖 shone. ' * 45}1';
  final point = source.indexOf('📖');
  final stop = source.length;
  final split = source.indexOf('The', point + 110);
  final markup = ChapterStyle(
    source,
    [
      {'kind': 'heading', 'start': 0, 'end': 5, 'level': 1},
      {'kind': 'epigraph', 'start': 7, 'end': 15},
      {'kind': 'em', 'start': 17, 'end': 26},
      {'kind': 'strong', 'start': 21, 'end': 26},
      {
        'kind': 'note',
        'start': point,
        'end': point + 1,
        'note': 'split surrogate',
      },
      {
        'kind': 'note',
        'start': stop - 1,
        'end': stop,
        'note': 'The winter lamp.',
      },
      {'kind': 'figure', 'start': split, 'end': split, 'image': 'lamp.png'},
      {'kind': 'figure', 'start': stop, 'end': stop, 'image': 'gate.png'},
    ],
    href: 'a',
    annotations: [
      Annotation.fromJson({
        'id': 'note',
        'bookId': 'book',
        'href': 'a',
        'start': 21,
        'end': 26,
        'quote': 'light',
        'body': '',
      }),
      Annotation.fromJson({
        'id': 'stale',
        'bookId': 'book',
        'href': 'a',
        'start': 0,
        'end': 5,
        'quote': 'stale',
        'body': '',
      }),
    ],
  );
  test(
    'headings, overlapping emphasis, marks and chapter opening preserve source',
    () {
      final span = markup.span(0, stop, base, true);
      expect(span.toPlainText(), source);
      final pieces = span.children!.cast<TextSpan>();
      expect(pieces.first.style!.fontSize, 29);
      expect(pieces.first.style!.backgroundColor, isNull);
      final word = pieces.firstWhere((s) => s.text == 'light');
      expect(word.style!.fontStyle, FontStyle.italic);
      expect(word.style!.fontWeight, FontWeight.w600);
      expect(word.style!.backgroundColor, isNotNull);
      expect(pieces.any((s) => s.style!.fontSize == 46), isTrue);
      expect(
        markup
            .span(0, stop, base, false)
            .children!
            .any((s) => s.style!.fontSize == 46),
        isFalse,
      );
      expect(markup.notes.single.body, 'The winter lamp.');
    },
  );
  testWidgets(
    'an inline figure keeps the heading and following text together when there is space',
    (t) async {
      const body = 'The light\n\nThe storm\n\nThe lamp burned on.';
      final at = body.indexOf('The lamp');
      final marks = ChapterStyle(body, [
        {'kind': 'heading', 'start': body.indexOf('The storm'), 'end': at - 2},
        {'kind': 'figure', 'start': at, 'end': at, 'image': 'lamp.png'},
      ]);
      final layout = PageLayout(
        body,
        base,
        TextScaler.noScaling,
        const Size(440, 960),
        markup: marks,
      );
      expect(layout.page(0).end, body.length);
      expect(layout.pictures(0, body.length).single.path, 'lamp.png');
      const window = PassageWindow(kAlwaysCompleteAnimation, 200);
      expect(
        window.pageLift(layout, 0, body.length, (start: at, end: body.length)),
        greaterThan(100),
      );
      expect(window.pageLift(layout, 0, body.length, (start: 0, end: 6)), 0);
      final smaller = PageLayout(
        body,
        base,
        TextScaler.noScaling,
        const Size(440, 300),
        markup: marks,
      );
      final first = smaller.page(0);
      expect(
        first.end,
        anyOf(greaterThan(at), lessThanOrEqualTo(body.indexOf('The storm'))),
      );
    },
  );
  for (final d in Display.values) {
    testWidgets('rich text reflow keeps every offset on ${d.name}', (t) async {
      final layout = PageLayout(
        source,
        base,
        const TextScaler.linear(1.2),
        Size(d.w.clamp(210, 670), d.h - 245),
        markup: markup,
      );
      int at = 0;
      final output = StringBuffer();
      final figures = <String>[];
      while (at < stop) {
        final page = layout.page(at);
        expect(page.start, at);
        expect(page.end, greaterThan(at));
        expect(validOffsets(source, at, page.end), isTrue);
        output.write(layout.span(at, page.end).toPlainText());
        figures.addAll(layout.pictures(at, page.end).map((f) => f.path));
        at = page.end;
      }
      expect(figures, ['lamp.png', 'gate.png']);
      expect(output.toString(), source);
      final current = layout.page(point);
      expect(current.start, lessThanOrEqualTo(point));
      expect(current.end, greaterThan(point));
    });
  }
}
