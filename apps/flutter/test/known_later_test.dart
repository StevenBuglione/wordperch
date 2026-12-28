import 'dart:convert';

import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoDialogAction;
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/conversations.dart';
import 'package:wordperch_playground/reader/chats/known.dart';
import 'package:wordperch_playground/reader/chats/memory.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';

void main() {
  for (final language in ['en', 'es']) {
    testWidgets('what is kept from later in a book can be forgotten unread, '
        'in $language', (tester) async {
      tester.view.physicalSize = const Size(402, 874);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      final w = ReaderStrings(language);
      var later = 3;
      final changes = <String>[];
      final api = Api(
        Uri.parse('https://reader.invalid'),
        client: MockClient((request) async {
          if (request.method != 'GET') {
            changes.add('${request.method} ${request.url.path}');
            later = 0;
            return http.Response('', 204);
          }
          return http.Response(
            jsonEncode({
              'book': 'b',
              'title': 'The Lantern',
              'ai': true,
              'chats': <Object>[],
              'chatCount': 0,
              'laterChats': 1,
              'archivedChats': 0,
              'known': <Object>[],
              'laterKnown': later,
              'notes': {'count': 0, 'newest': <Object>[]},
              'highlights': {'count': 0, 'newest': <Object>[]},
              'cardsDue': 0,
              'hasRecap': false,
              'hasQuiz': false,
            }),
            200,
          );
        }),
      );
      final memory = BookMemory(Conversations(api, 'u'), null);
      addTearDown(() {
        memory.dispose();
        api.close();
      });
      await tester.runAsync(() => memory.load('b'));
      await tester.pumpWidget(
        MaterialApp(
          locale: Locale(language),
          supportedLocales: [Locale(language)],
          localizationsDelegates: const [
            ReaderStringsDelegate(),
            ...GlobalMaterialLocalizations.delegates,
          ],
          home: Scaffold(
            body: ListenableBuilder(
              listenable: memory,
              builder: (context, _) {
                final space = memory.of('b')!;
                return KnownPassage(
                  space.known,
                  () => showKnown(
                    context,
                    memory,
                    place: 'b',
                    fixed: const [],
                    name: (_, source) => source.title,
                    open: (_) {},
                  ),
                  later: space.knownLater,
                );
              },
            ),
          ),
        ),
      );
      expect(find.text(w.aiBookKnownOnlyLater), findsOneWidget);
      expect(find.textContaining('3'), findsNothing);

      await tester.tap(find.text(w.aiBookKnownOnlyLater));
      await tester.pumpAndSettle();
      expect(find.text(w.aiBookKnownNone), findsNothing);
      await tester.tap(find.text(w.aiBookForgetAll));
      await tester.pumpAndSettle();
      expect(find.text(w.aiBookForgetAllBody), findsOneWidget);
      expect(changes, isEmpty);

      await tester.tap(
        find.widgetWithText(CupertinoDialogAction, w.aiBookForgetAllAction),
      );
      await tester.runAsync(() => Future<void>.delayed(Duration.zero));
      await tester.pumpAndSettle();
      expect(changes, ['DELETE /api/v2/me/ai/books/b/known']);
      expect(find.text(w.aiBookKnownOnlyLater), findsNothing);
      expect(find.text(w.aiBookForgetAll), findsNothing);
      expect(find.text(w.aiBookKnownNone), findsOneWidget);
    });
  }
}
