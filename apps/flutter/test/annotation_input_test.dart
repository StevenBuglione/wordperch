import 'dart:convert';

import 'package:appflowy_editor/appflowy_editor.dart' as af;
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/features/notebook/manuscript_view.dart';
import 'package:wordperch_playground/reader/application.dart';

import 'library_test.dart' show click;
import 'notebook_connected_test.dart' show entry;
import 'reader_ui_test.dart' show fixture;

void main() {
  testWidgets(
    'AppFlowy keeps literal markers, IME and multiline paste on save and reopen',
    (t) async {
      final stored = {...entry, 'body': ''};
      var changes = 0;
      final api = fixture(
        entries: [stored],
        intercept: (r) async {
          if (r.url.path.endsWith('/notes/n') && r.method != 'GET') {
            changes++;
            stored['body'] = (jsonDecode(r.body) as Map)['body'];
            return http.Response.bytes(utf8.encode(jsonEncode(stored)), 200);
          }
          return null;
        },
      );
      await t.pumpWidget(ReaderApplication(api));
      await t.pumpAndSettle();
      for (final label in ['Notebook', 'Chapter 1 The Lantern', 'Edit note']) {
        await click(t, label);
      }
      final buffer = t
          .widget<ManuscriptView>(find.byType(ManuscriptView))
          .buffer;
      buffer.caret(0);
      await t.pumpAndSettle();
      expect(t.testTextInput.hasAnyClients, true);
      final prefix = t.testTextInput.editingState!['text'] as String;
      Future<void> type(String next, {int? composing}) async {
        final value = prefix + next;
        t.testTextInput.updateEditingValue(
          TextEditingValue(
            text: value,
            selection: TextSelection.collapsed(offset: value.length),
            composing: composing == null
                ? TextRange.empty
                : TextRange(
                    start: prefix.length + composing,
                    end: value.length,
                  ),
          ),
        );
        await t.pumpAndSettle();
      }

      await type('#');
      await type('# ');
      expect(buffer.projection.text, '# ');
      await type('# か', composing: 2);
      await type('# かな', composing: 2);
      await type('# 仮名');
      expect(buffer.projection.text, '# 仮名');
      const extra = '\n\n- Read 📖\n#notes';
      af.AppFlowyClipboard.mockSetData(
        const af.AppFlowyClipboardData(text: extra),
      );
      addTearDown(() => af.AppFlowyClipboard.mockSetData(null));
      await t.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
      await t.sendKeyEvent(LogicalKeyboardKey.keyV);
      await t.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
      await t.pumpAndSettle();
      const expected = '# 仮名$extra';
      expect(buffer.projection.text, expected);
      await t.tap(find.widgetWithText(TextButton, 'Save'));
      await t.pumpAndSettle();
      expect(changes, 1);
      expect(stored['body'], expected);
      await click(t, 'Edit note');
      expect(
        t
            .widget<ManuscriptView>(find.byType(ManuscriptView))
            .buffer
            .content
            .plain,
        expected,
      );
      await t.pumpWidget(const SizedBox.shrink());
    },
    semanticsEnabled: false,
  );

  for (final composing in [false, true]) {
    testWidgets(
      'Select all replaces both AppFlowy paragraphs (composing $composing)',
      (t) async {
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = const Size(1194, 834);
        addTearDown(t.view.reset);
        await t.pumpWidget(
          ReaderApplication(
            fixture(
              entries: [
                {...entry, 'body': 'First line\nSecond line'},
              ],
            ),
          ),
        );
        await t.pumpAndSettle();
        for (final label in [
          'Notebook',
          'Chapter 1 The Lantern',
          'Edit note',
        ]) {
          await click(t, label);
        }
        final buffer = t
            .widget<ManuscriptView>(find.byType(ManuscriptView))
            .buffer;
        expect(buffer.projection.text, 'First line\nSecond line');
        if (composing) {
          final value = TextEditingValue.fromJSON(
            t.testTextInput.editingState!,
          );
          final start = value.text.indexOf('First');
          expect(start, isNonNegative);
          t.testTextInput.updateEditingValue(
            value.copyWith(
              composing: TextRange(start: start, end: start + 5),
            ),
          );
          await t.pumpAndSettle();
        }
        await t.sendKeyDownEvent(
          LogicalKeyboardKey.controlLeft,
          platform: 'android',
        );
        await t.sendKeyEvent(LogicalKeyboardKey.keyA, platform: 'android');
        await t.sendKeyUpEvent(
          LogicalKeyboardKey.controlLeft,
          platform: 'android',
        );
        await t.pumpAndSettle();
        expect(buffer.state.selection?.start.path, [0]);
        expect(buffer.state.selection?.end.path, [1]);
        expect(buffer.state.selection?.end.offset, 'Second line'.length);
        await t.sendKeyEvent(LogicalKeyboardKey.backspace, platform: 'android');
        await t.pumpAndSettle();
        expect(buffer.projection.text, isEmpty);
        final text = t.testTextInput.editingState!['text'] as String;
        t.testTextInput.updateEditingValue(
          TextEditingValue(
            text: '${text}Replacement',
            selection: TextSelection.collapsed(
              offset: text.length + 'Replacement'.length,
            ),
          ),
        );
        await t.pumpAndSettle();
        expect(buffer.projection.text, 'Replacement');
        await t.pumpWidget(const SizedBox.shrink());
      },
      semanticsEnabled: false,
    );
  }

  for (final accessible in [true, false]) {
    testWidgets(
      'edit saved study marker and mention from the book index (accessible $accessible)',
      (t) async {
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = const Size(1194, 834);
        addTearDown(t.view.reset);
        final stored = {...entry, 'body': 'The pier\n\nAsk @we\n\n#recap'};
        final companion = {
          ...entry,
          'id': 'q',
          'title': 'Chapter 2',
          'body': '#ocean #reflection',
        };
        var calls = 0;
        final api = fixture(
          entries: [stored, companion],
          intercept: (r) async {
            if (r.url.path.endsWith('/books/test/xray')) {
              calls++;
              expect(r.url.queryParameters, {'scope': 'book'});
              return http.Response(
                jsonEncode({
                  'scope': 'book',
                  'entries': [
                    for (final (kind, name) in [
                      ('person', 'Aria West'),
                      ('place', 'West Bay'),
                    ])
                      {
                        'kind': kind,
                        'name': name,
                        'mentions': 1,
                        'total': 1,
                        'firstChapter': 1,
                      },
                  ],
                }),
                200,
              );
            }
            if (r.url.path.endsWith('/notes/n') && r.method != 'GET') {
              stored['body'] = (jsonDecode(r.body) as Map)['body'];
              return http.Response(jsonEncode(stored), 200);
            }
            return null;
          },
        );
        await t.pumpWidget(ReaderApplication(api));
        await t.pumpAndSettle();
        for (final label in [
          'Notebook',
          'Chapter 1 The Lantern',
          'Edit note',
        ]) {
          await click(t, label);
        }
        expect(calls, 1);
        expect(find.text('Keep as saved recap'), findsOneWidget);
        if (accessible) {
          final editor = t.widget<TextField>(
            find.byWidgetPredicate(
              (w) => w is TextField && w.decoration?.labelText == 'Thought',
            ),
          );
          editor.controller!.selection = TextSelection.collapsed(
            offset: editor.controller!.text.length,
          );
        } else {
          t.widget<ManuscriptView>(find.byType(ManuscriptView)).buffer.caret(2);
        }
        await t.pumpAndSettle();
        expect(find.text('@West Bay'), findsNothing);
        await t.tap(find.text('@Aria West'));
        await t.pumpAndSettle();
        expect(find.text('#reflection'), findsNothing);
        await t.tap(find.widgetWithText(ActionChip, '#ocean'));
        await t.pumpAndSettle();
        await t.tap(find.text('Keep as saved recap'));
        await t.pumpAndSettle();
        await t.tap(find.widgetWithText(Tab, 'Flashcard'));
        await t.pumpAndSettle();
        expect(
          t
              .widget<TextField>(
                find.byWidgetPredicate(
                  (w) =>
                      w is TextField && w.decoration?.labelText == 'Question',
                ),
              )
              .controller!
              .text,
          'The pier',
        );
        await t.tap(find.widgetWithText(Tab, 'Note'));
        await t.pumpAndSettle();
        await t.tap(find.widgetWithText(TextButton, 'Save'));
        await t.pumpAndSettle();
        expect(stored['body'], 'The pier\n\nAsk @Aria West #ocean');
        await t.pumpWidget(const SizedBox.shrink());
      },
      semanticsEnabled: accessible,
    );
  }
}
