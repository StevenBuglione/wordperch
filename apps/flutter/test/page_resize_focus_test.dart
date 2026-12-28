import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final letters in const [1.0, 1.5]) {
    testWidgets(
      'A note being written keeps its keyboard, words and book in every '
      'window, text x$letters',
      (tester) async {
        final heard = tester.ensureSemantics();
        final saved = <String, Object?>{};
        http.Response? keep(http.BaseRequest request) {
          if (request is http.Request && request.method == 'PATCH') {
            saved[request.url.path] = jsonDecode(request.body);
          }
          return null;
        }

        await PhoneTour.run(tester, textScale: letters, replies: {'*': keep}, (
          tour,
        ) async {
          await tour.visit(['notebook']);
          await tour.tap('All highlights and notes');
          await tour.tap('The missing bridge');
          final passage = find
              .textContaining('Mara traced the tide lines')
              .hitTestable();
          expect(find.text('The River Gate').hitTestable(), findsWidgets);
          await tour.tap('Edit note');
          expect(passage, findsOneWidget);
          final field = find.byWidgetPredicate(
            (it) => it is EditableText && it.controller.text.isNotEmpty,
          );
          await tester.enterText(field, 'A draft that stays');
          await tour.settle();
          final writing = FocusManager.instance.primaryFocus;
          expect(tester.testTextInput.hasAnyClients, isTrue);
          for (final window in const [
            Size(1194, 834),
            Size(834, 1194),
            Size(590, 834),
            Size(1194, 834),
            Size(402, 874),
            Size(1440, 900),
            Size(874, 402),
          ]) {
            tester.view.physicalSize = window;
            await tour.settle();
            expect(
              FocusManager.instance.primaryFocus,
              same(writing),
              reason: '$window',
            );
            expect(
              tester.testTextInput.hasAnyClients,
              isTrue,
              reason: '$window',
            );
            expect(
              tester.widget<EditableText>(field).controller.text,
              'A draft that stays',
            );
            expect(passage, findsOneWidget, reason: '$window');
          }
          await tour.tap('Save');
          await tour.settle(30);
          expect(saved, {
            '/api/v2/notes/n': {
              'body': 'A draft that stays',
              'expectedRevision': 2,
            },
          });
          final read = tester.widgetList<EditableText>(field);
          expect(read.map((it) => it.readOnly), everyElement(isTrue));
          expect(read.map((it) => it.controller.text), [
            'A draft that stays',
            contains('Mara traced the tide lines'),
          ]);
          expect(find.text('The River Gate').hitTestable(), findsWidgets);
        }, screen: const Size(834, 1194));
        heard.dispose();
      },
    );
  }
}
