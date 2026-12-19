import 'dart:async';
import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/api.dart' show Json;
import 'package:wordperch_playground/data/api/models.g.dart' show Home;
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/discovery.dart';
import 'package:wordperch_playground/data/reader_account.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/home_settings.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/i18n/language_picker.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/shelves.dart';

import 'reader_models_test.dart' show ok;
import 'reader_ui_test.dart' show fixture;

Future<DeviceStyle> stored(Map<String, String> entries) async => DeviceStyle(
  await ReadingSettings.open(
    null,
    read: (keys) async => {
      for (final k in keys)
        if (entries.containsKey(k)) k: entries[k]!,
    },
    write: (delta) async {
      for (final e in delta.entries) {
        if (e.value == null) {
          entries.remove(e.key);
        } else {
          entries[e.key] = e.value!;
        }
      }
    },
  ),
);

void main() {
  testWidgets('only built-in row headings and their settings follow Spanish', (
    t,
  ) async {
    final style = await stored({'ui.language': 'es'});
    final session = LibrarySession(
      Access(fixture(), browser: false),
      ReaderIdentity.fromJson({
        'id': 'reader',
        'name': 'Reader',
        'role': 'reader',
      }),
    );
    addTearDown(session.dispose);
    const book = {
      'id': 'example',
      'title': 'The Lantern',
      'library': 'Library',
      'progressPercent': 0,
      'coverPath': 'cover',
    };
    final data = homeOf({
      'books': [book],
      'shelves': [
        {
          'id': 'shelf',
          'title': 'Recently added',
          'books': [book],
        },
      ],
    });
    Future<void> put(Widget child) async {
      await t.pumpWidget(
        MaterialApp(
          locale: const Locale('es'),
          supportedLocales: readerLocales,
          localizationsDelegates: const [
            ReaderStringsDelegate(),
            ...GlobalMaterialLocalizations.delegates,
          ],
          home: StyleScope(style, child: Scaffold(body: child)),
        ),
      );
      await t.pumpAndSettle();
    }

    for (final row in [...data.groups['recent']!, ...data.groups['shelf']!]) {
      await put(BookShelf(session, row, (_) {}));
      expect(
        find.text(
          row.builtIn == null ? 'Recently added' : 'Añadidos recientemente',
        ),
        findsOneWidget,
      );
    }
    await put(const HomeSettings());
    expect(find.text('También leyendo'), findsOneWidget);
    expect(find.text('A continuación'), findsOneWidget);
    expect(find.text('Añadidos recientemente'), findsOneWidget);
  });
  test('named replacements never expand placeholders in user content', () {
    const spanish = ReaderStrings('es');
    expect(spanish.appTabTop(r'Home %1$s'), r'Home %1$s, arriba');
    expect(spanish.monthsLong.length, 12);
    expect(spanish.agoMinutes(1, 1), 'hace 1 min');
    expect(languageLocale('device'), isNull);
    expect(languageLocale('bad'), isNull);
    expect(const ReaderStrings('en-XA').commonCancel, startsWith('⟦'));
  });
  test(
    'old server preferences cannot override an explicit selection or another session',
    () async {
      final initial = Completer<void>();
      final account = ReaderAccount(
        fixture(
          intercept: (r) async {
            if (r.method == 'PUT') return ok(jsonDecode(r.body) as Object);
            await initial.future;
            return ok({
              'values': {'ui.language': 'en'},
            });
          },
        ),
      );
      final state = await stored({});
      final request = state.restoreLanguage(account, () => true);
      await state.chooseLanguage(account, 'es');
      initial.complete();
      await request;
      expect(state.language, 'es');
      await state.restoreLanguage(account, () => false);
      expect(state.language, 'es');
    },
  );

  for (final d in Display.values) {
    testWidgets(
      '${d.name} UI language migration keeps content unchanged and preserves reader roles',
      (t) async {
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = Size(d.w, d.h);
        addTearDown(t.view.reset);
        final storage = {'ui.language': 'es'};
        final state = await stored(storage);
        final writes = <String>[];
        final account = ReaderAccount(
          fixture(
            tv: d.couch,
            intercept: (r) async {
              expect(r.method, 'PUT');
              expect(
                r.url.path,
                d.couch
                    ? '/api/v2/display/me/preferences'
                    : '/api/v2/me/preferences',
              );
              writes.add(r.body);
              return ok(jsonDecode(r.body) as Object);
            },
          ),
        );
        await t.pumpWidget(
          ListenableBuilder(
            listenable: state,
            builder: (_, child) => MaterialApp(
              locale: languageLocale(state.language),
              supportedLocales: readerLocales,
              localizationsDelegates: const [
                ReaderStringsDelegate(),
                ...GlobalMaterialLocalizations.delegates,
              ],
              home: StyleScope(
                state,
                child: Scaffold(
                  body: Builder(
                    builder: (context) => Column(
                      children: [
                        Text(context.words.appTabHome),
                        const Text('Home'),
                        LanguagePicker(account),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
        );
        await t.pumpAndSettle();
        expect(find.text('Inicio'), findsOneWidget);
        expect(find.text('Home'), findsOneWidget);
        await t.tap(find.text('Idioma'));
        await t.pumpAndSettle();
        await t.tap(find.text('Idioma del dispositivo'));
        await t.pumpAndSettle();
        expect(find.text('Home'), findsNWidgets(2));
        expect(writes, ['{"values":{"ui.language":"device"}}']);
        expect(storage.containsKey('ui.language'), isFalse);
        expect(t.takeException(), isNull);
      },
    );
  }
}

Discovery homeOf(Json value) => Discovery(
  Home.fromJson({
    'readerName': 'Reader',
    'canRead': true,
    'books': <Json>[],
    'notes': <Json>[],
    ...value,
  }),
);
