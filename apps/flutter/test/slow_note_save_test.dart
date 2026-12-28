import 'dart:convert';

import 'package:appflowy_editor/appflowy_editor.dart' as af;
import 'package:appflowy_editor/src/editor/editor_component/service/keyboard_service_widget.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/annotation_editor.dart';
import 'package:wordperch_playground/ui/editor/manuscript.dart';

import 'support/phone_tour.dart';

const _phones = TargetPlatformVariant({
  TargetPlatform.android,
  TargetPlatform.iOS,
});
const _short = 'Who opened it', _whole = 'Who opened it?!';

class _SlowServer {
  final notes = <String, Map<String, dynamic>>{};

  Future<http.Response?> _answer(http.BaseRequest request) async {
    if (request is! http.Request || request.method == 'GET') return null;
    final sent = jsonDecode(request.body);
    if (sent is! Map<String, dynamic> || !sent.containsKey('body')) return null;
    await Future<void>.delayed(const Duration(seconds: 2));
    final adds = sent.containsKey('quote');
    final id = adds
        ? sent['id'] as String? ?? 'unnamed-${notes.length}'
        : request.url.pathSegments.last;
    final old = notes[id];
    if (!adds && old?['revision'] != sent['expectedRevision']) {
      return http.Response('{"code":"note_changed"}', 409);
    }
    final note = notes[id] = {
      ...?old,
      ...sent,
      'id': id,
      'bookId': 'test',
      'revision': (old?['revision'] as int? ?? 0) + 1,
    };
    return http.Response(
      jsonEncode(note),
      200,
      headers: {'content-type': 'application/json; charset=utf-8'},
    );
  }

  Map<String, Object> get replies => {'*': _answer};
}

const Passage _passage = (
  book: 'test',
  href: 'chapter-1',
  text: 'The gate stood open. Nobody came through it.',
  start: 0,
  end: 20,
  chapter: 1,
);

Future<void> _types(WidgetTester tester, String text) async {
  final usual = find.byType(af.AppFlowyEditor);
  if (usual.evaluate().isEmpty) {
    final field = find.byType(TextField).hitTestable().first;
    tester.widget<TextField>(field).controller!.text = text;
    return;
  }
  final service = tester
      .state<KeyboardServiceWidgetState>(find.byType(KeyboardServiceWidget))
      .textInputService;
  expect(service.attached, isTrue);
  service.updateEditingValue(
    TextEditingValue(
      text: ' $text',
      selection: TextSelection.collapsed(offset: text.length + 1),
    ),
  );
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final usual in [true, false]) {
    testWidgets(
      'Over a slow connection Save, two more letters and Save again leave one '
      'note with every letter in the ${usual ? 'usual' : 'plain'} editor',
      (tester) async {
        final server = _SlowServer();
        await PhoneTour.run(
          tester,
          screen: const Size(402, 874),
          replies: server.replies,
          (tour) async {
            await tour.show(
              AnnotationEditor(tour.session.notes, passage: _passage),
            );
            if (usual) {
              await tester.tap(
                find.byType(af.AppFlowyEditor).hitTestable(),
                warnIfMissed: false,
              );
              await tester.pump(const Duration(milliseconds: 400));
            }
            await _types(tester, _short);
            await tester.pump(Manuscript.held * 2);
            final save = tester.getCenter(find.text('Save').hitTestable());
            await tester.tapAt(save);
            await tester.pump(const Duration(milliseconds: 500));
            expect(find.text('Save'), findsNothing);
            await _types(tester, _whole);
            await tester.pump(Manuscript.held * 2);
            await tester.tapAt(save);
            for (var second = 0; second < 6; second++) {
              await tester.pump(const Duration(seconds: 1));
            }
            await tour.settle(4);
            expect(server.notes, hasLength(1));
            expect(server.notes.values.single['body'], _whole);
            expect(server.notes.values.single['revision'], 2);
            expect(find.byType(AnnotationEditor), findsNothing);
          },
        );
      },
      semanticsEnabled: !usual,
      variant: _phones,
    );
  }
}
