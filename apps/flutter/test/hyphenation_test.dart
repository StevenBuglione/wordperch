import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/chapter_style.dart';
import 'package:wordperch_playground/reader/hyphenation.dart';
import 'package:wordperch_playground/reader/page_layout.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  const style = TextStyle(fontSize: 10, height: 1);
  const channel = MethodChannel('wordperch/paragraph');
  final messenger =
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
  tearDown(() => messenger.setMockMethodCallHandler(channel, null));

  test('only native Android can request automatic hyphenation', () {
    for (final platform in TargetPlatform.values) {
      debugDefaultTargetPlatformOverride = platform;
      expect(androidHyphenation, platform == TargetPlatform.android);
    }
    debugDefaultTargetPlatformOverride = null;
  });

  test('skip epigraphs, headings, punctuation and surrogate pairs', () async {
    const chapter = 'Title\n\nWords\n\n📚 one example here.';
    final body = chapter.indexOf('ple');
    final marks = ChapterStyle(chapter, [
      {'start': 0, 'end': 5, 'kind': 'heading'},
      {'start': 7, 'end': 12, 'kind': 'epigraph'},
    ]);
    messenger.setMockMethodCallHandler(channel, (call) async {
      expect(call.method, 'breaks');
      final args = call.arguments as Map;
      expect(args['text'], chapter);
      expect(args['size'], 15);
      return [-3, 2, 9, 15, 16, 17, body, body, 300];
    });
    expect(
      await paragraphBreaks(
        chapter,
        style,
        const TextScaler.linear(1.5),
        99,
        marks,
        current: () => true,
      ),
      [body],
    );
  });

  test('cancel late dictionary results when the chapter changes', () async {
    final submitted = Completer<List<int>>();
    messenger.setMockMethodCallHandler(channel, (call) => submitted.future);
    var active = true;
    final response = paragraphBreaks(
      'example',
      style,
      TextScaler.noScaling,
      91,
      null,
      current: () => active,
    );
    active = false;
    submitted.complete([4]);
    expect(await response, isEmpty);
    messenger.setMockMethodCallHandler(channel, null);
    expect(
      await paragraphBreaks(
        'example',
        style,
        TextScaler.noScaling,
        91,
        null,
        current: () => true,
      ),
      isEmpty,
    );
  });

  testWidgets('only show a hyphen where Flutter actually wraps the word', (
    t,
  ) async {
    const text = 'one example';
    PageLayout build(double width, {double height = 400}) => PageLayout(
      text,
      style,
      TextScaler.noScaling,
      Size(width, height),
      hyphens: const [8],
      autoHyphens: true,
    );
    final run = build(93).run(0, text.length);
    expect(run.span.toPlainText(), 'one exam\u2010ple');
    for (int i = 0; i <= text.length; i++) {
      expect(run.sourceIndex(run.visualIndex(i)), i);
    }
    expect(run.sourceIndex(8), 8);
    expect(run.sourceIndex(9), 8);
    expect(build(200).run(0, text.length).span.toPlainText(), text);
    final narrow = build(93, height: 14);
    final first = narrow.page(0);
    expect(first.end, 8);
    expect(narrow.run(0, first.end).span.toPlainText(), 'one exam\u2010');
    expect(narrow.run(first.end, text.length).span.toPlainText(), 'ple');
    expect(narrow.page(8).previous, 0);
    expect(narrow.page(8).end, text.length);
  });
}
