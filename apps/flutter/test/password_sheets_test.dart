import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/admin/owner_form.dart';
import 'package:wordperch_playground/reader/devices/approval_prompt.dart';

const _right = 'six blue lanterns by the sea';

EditableText _entry(WidgetTester tester) =>
    tester.widget<EditableText>(find.byType(EditableText).last);

Future<void> _open(
  WidgetTester tester,
  Size size,
  void Function(BuildContext context) open,
) async {
  tester.view
    ..physicalSize = size
    ..devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    MaterialApp(
      home: Builder(
        builder: (context) => Scaffold(
          body: TextButton(
            onPressed: () => open(context),
            child: const Text('Open'),
          ),
        ),
      ),
    ),
  );
  await tester.tap(find.text('Open'));
  await tester.pumpAndSettle();
}

void main() {
  for (final (name, size) in [
    ('phone', const Size(402, 874)),
    ('wide window', const Size(1440, 900)),
  ]) {
    testWidgets('a password can be typed and sent with Go on a $name', (
      tester,
    ) async {
      final sent = <String>[];
      bool? accepted;
      await _open(tester, size, (context) async {
        accepted = await adminPassword(context, (password) async {
          sent.add(password);
          return password == _right ? null : (_) => 'Not that one';
        });
      });
      expect(_entry(tester).focusNode.hasFocus, isTrue);
      expect(_entry(tester).textInputAction, TextInputAction.go);

      await tester.testTextInput.receiveAction(TextInputAction.go);
      await tester.pumpAndSettle();
      expect(sent, isEmpty);
      expect(_entry(tester).focusNode.hasFocus, isTrue);

      tester.testTextInput.enterText('wrong');
      await tester.pump();
      await tester.testTextInput.receiveAction(TextInputAction.go);
      await tester.pumpAndSettle();
      expect(find.text('Not that one'), findsOneWidget);
      expect(_entry(tester).focusNode.hasFocus, isTrue);

      tester.testTextInput.enterText(_right);
      await tester.pump();
      await tester.testTextInput.receiveAction(TextInputAction.go);
      await tester.pumpAndSettle();
      expect(sent, ['wrong', _right]);
      expect(accepted, isTrue);
      expect(find.byType(EditableText), findsNothing);
    });
  }

  testWidgets('a form that starts with other words leaves the keyboard shut', (
    tester,
  ) async {
    Map<String, String>? given;
    await _open(tester, const Size(402, 874), (context) async {
      given = await ownerForm(context, (_) => 'Connect', [
        OwnerField('address', (_) => 'Address'),
        OwnerField('key', (_) => 'Key', secret: true),
      ]);
    });
    expect(tester.testTextInput.isVisible, isFalse);
    await tester.enterText(find.byType(TextField).first, 'https://example.com');
    await tester.enterText(find.byType(TextField).last, 'made-up');
    await tester.testTextInput.receiveAction(TextInputAction.go);
    await tester.pumpAndSettle();
    expect(given, {'address': 'https://example.com', 'key': 'made-up'});
  });
}
