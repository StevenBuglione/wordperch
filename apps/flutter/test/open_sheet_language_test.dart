import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/admin/owner_form.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/ui/spoken_barrier.dart';

Future<ValueNotifier<Locale>> _app(
  WidgetTester tester,
  Size size,
  void Function(BuildContext context) open,
) async {
  tester.view
    ..physicalSize = size
    ..devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  final language = ValueNotifier(const Locale('en'));
  addTearDown(language.dispose);
  await tester.pumpWidget(
    ValueListenableBuilder(
      valueListenable: language,
      builder: (_, locale, _) => MaterialApp(
        locale: locale,
        supportedLocales: readerLocales,
        localizationsDelegates: const [
          ReaderStringsDelegate(),
          ...GlobalMaterialLocalizations.delegates,
        ],
        home: Builder(
          builder: (context) => Scaffold(
            body: TextButton(
              onPressed: () => open(context),
              child: const Text('Open'),
            ),
          ),
        ),
      ),
    ),
  );
  await tester.tap(find.text('Open'));
  await tester.pumpAndSettle();
  return language;
}

String? _barrier(WidgetTester tester) => tester
    .widgetList<ModalBarrier>(find.byType(ModalBarrier))
    .last
    .semanticsLabel;

void main() {
  for (final (name, size, english, spanish) in [
    ('a phone', const Size(402, 874), 'Scrim', 'Sombreado'),
    ('a wide window', const Size(1440, 900), 'Dismiss', 'Cerrar'),
  ]) {
    testWidgets('an open form follows the language on $name', (tester) async {
      final language = await _app(
        tester,
        size,
        (context) => ownerForm(
          context,
          (w) => w.adminDoorPasswordTitle,
          [OwnerField('name', (w) => w.settingsPassword, value: 'x')],
          send: (_) async =>
              (ReaderStrings w) => w.adminDoorLocked,
        ),
      );
      await tester.tap(find.text(const ReaderStrings('en').commonSave));
      await tester.pumpAndSettle();
      expect(
        find.text(const ReaderStrings('en').adminDoorLocked),
        findsOneWidget,
      );
      expect(_barrier(tester), english);
      language.value = const Locale('es');
      await tester.pumpAndSettle();
      expect(
        find.text(const ReaderStrings('es').adminDoorLocked),
        findsOneWidget,
      );
      expect(_barrier(tester), spanish);
    });
  }

  testWidgets('a dialog says how to close it in the new language', (
    tester,
  ) async {
    final language = await _app(
      tester,
      const Size(1440, 900),
      (context) => showSpokenDialog<void>(
        context: context,
        builder: (_) => const SizedBox(),
      ),
    );
    expect(_barrier(tester), 'Dismiss');
    language.value = const Locale('es');
    await tester.pumpAndSettle();
    expect(_barrier(tester), 'Cerrar');
  });

  testWidgets('a name given to a panel stays as it was given', (tester) async {
    final language = await _app(
      tester,
      const Size(1440, 900),
      (context) => showSpokenPanel<void>(
        context: context,
        barrierLabel: 'The River Gate',
        barrierColor: Colors.black38,
        transitionDuration: Duration.zero,
        pageBuilder: (_, _, _) => const SizedBox(),
      ),
    );
    language.value = const Locale('es');
    await tester.pumpAndSettle();
    expect(_barrier(tester), 'The River Gate');
  });
}
