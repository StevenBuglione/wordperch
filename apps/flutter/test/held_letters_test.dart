import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:appflowy_editor/appflowy_editor.dart' as af;
import 'package:appflowy_editor/src/editor/editor_component/service/keyboard_service_widget.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/notes.dart';
import 'package:wordperch_playground/reader/annotation_editor.dart';
import 'package:wordperch_playground/ui/editor/manuscript.dart';

import 'support/phone_tour.dart';

const _screen = Size(402, 874);
const _phones = TargetPlatformVariant({
  TargetPlatform.android,
  TargetPlatform.iOS,
});
const _before = 'The lamp was lit.';
const _typed = ' It burned all night';

Annotation _draft() => Annotation.fromJson(const {
  'id': 'draft',
  'bookId': 'test',
  'quote': 'The gate stood open.',
  'body': _before,
  'href': 'chapter-1',
  'start': 0,
  'end': 10,
  'chapter': 1,
  'title': 'The River Gate',
});

class _Kept {
  final bodies = <String>[];

  http.Response? _note(http.BaseRequest request) {
    if (request is! http.Request || request.method == 'GET') return null;
    final sent = jsonDecode(request.body);
    if (sent is Map && sent['body'] is String) {
      bodies.add(sent['body'] as String);
    }
    return null;
  }

  Map<String, Object> get replies => {'*': _note};
}

TextEditingValue _value(String text, {bool composing = false}) =>
    TextEditingValue(
      text: text,
      selection: TextSelection.collapsed(offset: text.length),
      composing: composing
          ? TextRange(start: text.lastIndexOf(' ') + 1, end: text.length)
          : TextRange.empty,
    );

Future<void> _typeLikeAPhone(
  WidgetTester tester, {
  bool word = false,
  Duration late = Duration.zero,
}) async {
  await tester.tap(
    find.byType(af.AppFlowyEditor).hitTestable(),
    warnIfMissed: false,
  );
  await tester.pump(const Duration(milliseconds: 400));
  final service = tester
      .state<KeyboardServiceWidgetState>(find.byType(KeyboardServiceWidget))
      .textInputService;
  expect(service.attached, isTrue);
  final value = _value(' $_before$_typed', composing: word);
  void arrives() => af.Debounce.debounce(
    service.debounceKey,
    Manuscript.held,
    () => service.updateEditingValue(value),
  );
  late == Duration.zero ? arrives() : Timer(late, arrives);
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  test('The editor holds letters back exactly as long as it is waited for', () {
    final config = File('.dart_tool/package_config.json').absolute;
    final package =
        ((jsonDecode(config.readAsStringSync()) as Map)['packages'] as List)
            .cast<Map<String, dynamic>>()
            .singleWhere((it) => it['name'] == 'appflowy_editor');
    final root = '${package['rootUri']}'.replaceFirst(RegExp(r'/*$'), '/');
    final source = File.fromUri(
      config.uri
          .resolve(root)
          .resolve(
            'lib/src/editor/editor_component/service/ime/'
            'non_delta_input_service.dart',
          ),
    ).readAsStringSync();
    expect(
      RegExp(
        r'isMobile\s*\? const Duration\(milliseconds: (\d+)\)\s*'
        r': Duration\.zero',
      ).allMatches(source).map((it) => it[1]),
      ['${Manuscript.held.inMilliseconds}'],
    );
  });

  for (final word in [false, true]) {
    testWidgets(
      word
          ? 'Save keeps a word the keyboard has not finished yet'
          : 'Save keeps letters typed a moment before it',
      (tester) async {
        final kept = _Kept();
        await PhoneTour.run(tester, screen: _screen, replies: kept.replies, (
          tour,
        ) async {
          await tour.show(
            AnnotationEditor(tour.session.notes, draft: _draft()),
          );
          await _typeLikeAPhone(tester, word: word);
          await tester.tap(find.text('Save').hitTestable());
          await tour.settle(8);
          expect(kept.bodies, ['$_before$_typed']);
        });
      },
      semanticsEnabled: false,
      variant: _phones,
    );
  }

  testWidgets(
    'Save keeps a letter that reaches the app just after it',
    (tester) async {
      final kept = _Kept();
      await PhoneTour.run(tester, screen: _screen, replies: kept.replies, (
        tour,
      ) async {
        await tour.show(AnnotationEditor(tour.session.notes, draft: _draft()));
        await _typeLikeAPhone(tester, late: const Duration(milliseconds: 40));
        await tester.tap(find.text('Save').hitTestable());
        await tour.settle(8);
        expect(kept.bodies, ['$_before$_typed']);
      });
    },
    semanticsEnabled: false,
    variant: _phones,
  );

  testWidgets(
    'Back asks about letters typed a moment before it',
    (tester) async {
      await PhoneTour.run(tester, screen: _screen, (tour) async {
        await tour.show(AnnotationEditor(tour.session.notes, draft: _draft()));
        await _typeLikeAPhone(tester);
        await tester.binding.handlePopRoute();
        await tour.settle(8);
        expect(find.text('Keep writing'), findsOneWidget);
        await tour.tap('Keep writing');
        expect(
          find.textContaining('burned all night', findRichText: true),
          findsWidgets,
        );
      });
    },
    semanticsEnabled: false,
    variant: _phones,
  );

  testWidgets(
    'Another kind of note keeps letters typed a moment before it',
    (tester) async {
      final kept = _Kept();
      await PhoneTour.run(tester, screen: _screen, replies: kept.replies, (
        tour,
      ) async {
        await tour.show(AnnotationEditor(tour.session.notes, draft: _draft()));
        await _typeLikeAPhone(tester);
        await tester.tap(find.text('Flashcard').hitTestable());
        await tour.settle(8);
        expect(
          find.textContaining('burned all night', findRichText: true),
          findsWidgets,
        );
      });
    },
    semanticsEnabled: false,
    variant: _phones,
  );

  testWidgets('The plain editor saves a word that is still being composed', (
    tester,
  ) async {
    final kept = _Kept();
    await PhoneTour.run(tester, screen: _screen, replies: kept.replies, (
      tour,
    ) async {
      await tour.show(AnnotationEditor(tour.session.notes, draft: _draft()));
      await tester.showKeyboard(find.byType(TextField).hitTestable().first);
      tester.testTextInput.updateEditingValue(
        _value('$_before$_typed', composing: true),
      );
      await tester.tap(find.text('Save').hitTestable());
      await tour.settle(8);
      expect(kept.bodies, ['$_before$_typed']);
    });
  }, variant: _phones);
}
