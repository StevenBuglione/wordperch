import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/left_text.dart';

void main() {
  late TextEditingController name, secret, fixed;
  late List<String> heard;

  Future<void> show(WidgetTester tester, {Widget? above}) async {
    name = TextEditingController();
    secret = TextEditingController();
    fixed = TextEditingController(text: 'fixed');
    heard = [];
    for (final field in [name, secret, fixed]) {
      addTearDown(field.dispose);
    }
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Stack(
            children: [
              Column(
                children: [
                  TextField(
                    key: const Key('name'),
                    controller: name,
                    onChanged: heard.add,
                    inputFormatters: [LengthLimitingTextInputFormatter(12)],
                  ),
                  TextField(
                    key: const Key('secret'),
                    controller: secret,
                    obscureText: true,
                  ),
                  TextField(
                    key: const Key('fixed'),
                    controller: fixed,
                    readOnly: true,
                  ),
                ],
              ),
              ?above,
            ],
          ),
        ),
      ),
    );
  }

  bool give(
    WidgetTester tester,
    String field,
    String text, {
    String before = '',
    bool hidden = false,
  }) => takeLeftText(
    tester.getCenter(find.byKey(Key(field))),
    before: before,
    text: text,
    hidden: hidden,
  );

  testWidgets('text left in a field reaches it and only it', (tester) async {
    await show(tester);
    await tester.tap(find.byKey(const Key('secret')));
    await tester.pump();
    expect(give(tester, 'name', 'ada'), isTrue);
    await tester.pump();
    expect([name.text, secret.text, fixed.text], ['ada', '', 'fixed']);
    expect(heard, ['ada']);
    expect(
      tester
          .widget<EditableText>(find.byType(EditableText).at(1))
          .focusNode
          .hasFocus,
      isTrue,
    );
  });

  testWidgets('a password goes only into a field that hides it', (
    tester,
  ) async {
    await show(tester);
    expect(give(tester, 'name', 'secret', hidden: true), isFalse);
    expect(give(tester, 'secret', 'ada'), isFalse);
    expect(give(tester, 'secret', 'secret', hidden: true), isTrue);
    expect([name.text, secret.text], ['', 'secret']);
  });

  testWidgets('what the app changed meanwhile stays', (tester) async {
    await show(tester);
    name.text = 'changed';
    expect(give(tester, 'name', 'late', before: 'old'), isFalse);
    expect(name.text, 'changed');
    expect(give(tester, 'name', 'filled'), isTrue);
    expect(name.text, 'filled');
  });

  testWidgets('a field keeps its own rules', (tester) async {
    await show(tester);
    expect(give(tester, 'fixed', 'other', before: 'fixed'), isFalse);
    expect(give(tester, 'name', 'far too long a name'), isTrue);
    expect([fixed.text, name.text], ['fixed', 'far too long']);
  });

  testWidgets('a covered field and an empty place take nothing', (
    tester,
  ) async {
    await show(tester, above: const ModalBarrier());
    expect(give(tester, 'name', 'ada'), isFalse);
    expect(
      takeLeftText(
        const Offset(400, 590),
        before: '',
        text: 'ada',
        hidden: false,
      ),
      isFalse,
    );
    expect(name.text, isEmpty);
  });
}
