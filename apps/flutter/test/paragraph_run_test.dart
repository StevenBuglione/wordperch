import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/text_anchor.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/chapter_style.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/page_layout.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;

void main() {
  const sample = 'Title\n\nMotto\n\nFirst line.\n\nSecond 📚 line.\n\nThird.';
  PageLayout layout(
    String source,
    double gap,
    double indent, {
    double height = 600,
  }) => PageLayout(
    source,
    const TextStyle(fontSize: 20, height: 1.5),
    TextScaler.noScaling,
    Size(580, height),
    gap: gap,
    indent: indent,
    markup: ChapterStyle(source, [
      {'kind': 'heading', 'start': 0, 'end': 5},
      {'kind': 'epigraph', 'start': 7, 'end': 12},
      {
        'kind': 'strong',
        'start': source.indexOf('Second'),
        'end': source.indexOf('Second') + 6,
      },
    ]),
  );

  testWidgets(
    'Ask underlines only the source range across styled runs without moving text',
    (t) async {
      final run = layout(sample, .82, 1.5).run(0, sample.length);
      final start = sample.indexOf('cond');
      final end = sample.indexOf(' line.', start);
      final marked = run.emphasize(start, end, Colors.blue);
      final ink = StringBuffer();
      marked.visitChildren((leaf) {
        if (leaf.style?.decoration == TextDecoration.underline) {
          ink.write(leaf.toPlainText());
        }
        return true;
      });
      expect(ink.toString(), sample.substring(start, end));
      expect(marked.toPlainText(), run.span.toPlainText());
      expect(run.emphasize(start, start, Colors.blue), same(run.span));
      expect(run.span.toPlainText(), contains('Second 📚 line.'));
    },
  );

  testWidgets(
    'Opening and heading stay flush and margins never enter the source',
    (t) async {
      for (final gap in [0.0, .4, .82, 1.4, 3.0]) {
        final page = layout(sample, gap, 1.5);
        final run = page.run(0, sample.length);
        final shown = run.span.toPlainText();
        expect(shown, contains('\u2003Second 📚 line.'));
        expect(shown, contains('\u2003Third.'));
        expect(shown.split('\u2003'), hasLength(3));
        for (final term in [
          'Title',
          'Motto',
          'First',
          'Second',
          '📚',
          'line.',
          'Third.',
        ]) {
          final i = sample.indexOf(term), v = shown.indexOf(term);
          expect(run.sourceIndex(v), i);
          expect(run.visualIndex(i), v);
          expect(
            sample.substring(
              run.sourceIndex(v),
              run.sourceIndex(v + term.length),
            ),
            term,
          );
        }
        expect(run.sourceIndex(shown.length), sample.length);
        final start = sample.indexOf('Second');
        final cut = page.run(start, sample.length);
        expect(cut.sourceIndex(1), 0);
        expect(cut.visualIndex(0), 1);
        expect(
          page.run(start + 1, sample.length).span.toPlainText(),
          startsWith('econd'),
        );
      }
    },
  );
  testWidgets('Gap and indent affect actual line metrics', (t) async {
    double height(double gap) {
      final p = layout(sample, gap, 0).measure(0, sample.length);
      try {
        return p.height;
      } finally {
        p.dispose();
      }
    }

    expect(height(0), lessThan(height(.4)));
    expect(height(.4), lessThan(height(.82)));
    expect(height(.82), lessThan(height(1.4)));
    final page = layout(sample, .4, 2.5);
    final start = sample.indexOf('Second');
    final p = page.measure(start, sample.length);
    try {
      expect(
        p.getOffsetForCaret(const TextPosition(offset: 1), Rect.zero).dx,
        closeTo(50, 2),
      );
    } finally {
      p.dispose();
    }
  });
  testWidgets('Two-column reflow keeps every original UTF-16 offset once', (
    t,
  ) async {
    final source = ('$sample\n\n' * 20).trim();
    for (final gap in [0.0, 1.4, 3.0]) {
      final page = layout(source, gap, 1.5, height: 152);
      int at = 0;
      while (at < source.length) {
        final spread = page.page(at, columns: 2);
        expect(spread.start, at);
        expect(spread.end, greaterThan(at));
        expect(validOffsets(source, at, spread.end), isTrue);
        expect(page.page(spread.end - 1, columns: 2), spread);
        final run = page.run(at, spread.end);
        expect(run.sourceIndex(run.span.toPlainText().length), spread.end - at);
        at = spread.end;
      }
      expect(at, source.length);
    }
  });
  testWidgets('Copy and save a highlighted passage across an indented break', (
    t,
  ) async {
    t.view.physicalSize = const Size(1150, 860);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    final saved = <Map<String, dynamic>>[];
    final api = fixture(
      chapterText: sample,
      intercept: (r) async {
        if (!r.url.path.endsWith('/books/test/notes')) return null;
        if (r.method == 'POST') {
          final note = <String, dynamic>{
            ...jsonDecode(r.body) as Map<String, dynamic>,
            'bookId': 'test',
            'id': 'example',
          };
          saved.add(note);
          return http.Response.bytes(utf8.encode(jsonEncode(note)), 200);
        }
        return http.Response.bytes(
          utf8.encode(jsonEncode({'notes': saved})),
          200,
        );
      },
    );
    final messenger =
        TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
    String? copied;
    messenger.setMockMethodCallHandler(SystemChannels.platform, (call) async {
      if (call.method == 'Clipboard.setData') {
        copied = (call.arguments as Map)['text'] as String;
      }
      return null;
    });
    addTearDown(
      () => messenger.setMockMethodCallHandler(SystemChannels.platform, null),
    );
    await t.pumpWidget(ReaderApplication(api));
    await t.pumpAndSettle();
    await click(t, 'Continue reading');
    final r = t.widget<PageBody>(find.byType(PageBody)).reader;
    r.adjust('paragraphs', 'none');
    r.adjust('indent', 'medium');
    await t.pumpAndSettle();
    final e = t.state<EditableTextState>(
      find
          .descendant(
            of: find.byType(SelectableText),
            matching: find.byType(EditableText),
          )
          .first,
    );
    final value = e.textEditingValue;
    expect(value.text, contains('\u2003Second'));
    e.widget.focusNode.requestFocus();
    await t.pumpAndSettle();
    e.userUpdateTextEditingValue(
      value.copyWith(
        selection: TextSelection(
          baseOffset: value.text.indexOf('First'),
          extentOffset: value.text.indexOf('Third') - 2,
        ),
      ),
      SelectionChangedCause.drag,
    );
    await t.pumpAndSettle();
    await t.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await t.sendKeyEvent(LogicalKeyboardKey.keyC);
    await t.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await t.pumpAndSettle();
    const quote = 'First line.\n\nSecond 📚 line.';
    expect(copied, quote);
    e.showToolbar();
    await t.pumpAndSettle();
    await t.tap(find.text('Highlight'));
    await t.pumpAndSettle();
    final note = saved.single;
    expect(note['start'], sample.indexOf(quote));
    expect(note['end'], sample.indexOf(quote) + quote.length);
    expect(note['quote'], quote);
    r.adjust('paragraphs', 'large');
    r.adjust('indent', 'book');
    await t.pumpAndSettle();
    expect(
      r.markup!.overlap(note['start'] as int, note['end'] as int)?.quote,
      quote,
    );
    await t.pumpWidget(const SizedBox());
    await t.pumpAndSettle();
  });
}
