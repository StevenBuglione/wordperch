import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/leave_page.dart';

import '../tool/leaving.dart';

class _Under extends StatelessWidget {
  const _Under(this.push);
  final void Function(BuildContext context) push;

  @override
  Widget build(BuildContext context) =>
      TextButton(onPressed: () => push(context), child: const Text('Under'));
}

void main() {
  Future<({BuildContext page, Future<Object?> answer})> opened(
    WidgetTester tester,
  ) async {
    late final Future<Object?> answer;
    late BuildContext page;
    await tester.pumpWidget(
      MaterialApp(
        home: _Under(
          (context) => answer = Navigator.push<Object?>(
            context,
            MaterialPageRoute(
              builder: (context) {
                page = context;
                return const Text('Form');
              },
            ),
          ),
        ),
      ),
    );
    await tester.tap(find.text('Under'));
    await tester.pumpAndSettle();
    return (page: page, answer: answer);
  }

  testWidgets('a page stays while it saves and closes with its answer', (
    tester,
  ) async {
    final form = await opened(tester);
    final saved = Completer<int>();
    final held = holdPage(form.page, () => saved.future);
    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();
    expect(find.text('Form'), findsOneWidget);
    saved.complete(7);
    leavePage(form.page, await held);
    await tester.pumpAndSettle();
    expect(find.text('Form'), findsNothing);
    expect(find.text('Under'), findsOneWidget);
    expect(await form.answer, 7);
  });

  testWidgets('a page can be left again after its save failed', (tester) async {
    final form = await opened(tester);
    await expectLater(
      holdPage<void>(form.page, () async => throw const FormatException('no')),
      throwsFormatException,
    );
    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();
    expect(find.text('Under'), findsOneWidget);
  });

  testWidgets('a page that already closed takes nothing with it', (
    tester,
  ) async {
    final form = await opened(tester);
    Navigator.pop(form.page);
    await tester.pump(const Duration(milliseconds: 40));
    expect(form.page.mounted, isTrue);
    leavePage(form.page, 'late');
    await tester.pumpAndSettle();
    expect(find.text('Under'), findsOneWidget);
    expect(await form.answer, isNull);
    leavePage(form.page, 'later');
    await tester.pumpAndSettle();
    expect(find.text('Under'), findsOneWidget);
  });

  testWidgets('a question that came up over a page stays open', (tester) async {
    final form = await opened(tester);
    unawaited(
      showDialog<void>(
        context: form.page,
        builder: (_) => const AlertDialog(title: Text('Question')),
      ),
    );
    await tester.pumpAndSettle();
    leavePage(form.page, 'saved');
    await tester.pumpAndSettle();
    expect(find.text('Question'), findsOneWidget);
    expect(await form.answer, 'saved');
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();
    expect(find.text('Under'), findsOneWidget);
  });

  test('a page that waited cannot close whatever is on top', () {
    for (final code in [
      'void a() async { await work(); if (mounted) Navigator.pop(context); }',
      'void a() async { await b(); if (mounted) { toast(); Navigator.pop(c, 1); } }',
      'void a() async { final d = await b(); if (d) return Navigator.of(context).pop(d); }',
      'void a() async { try { await b(); } finally { Navigator.pop(context); } }',
      'final a = Row(tap: () async { await b(); Navigator.pop(context); });',
    ]) {
      expect(
        violations('lib/reader/page.dart', code),
        hasLength(1),
        reason: code,
      );
    }
  });

  test('a button that closes its page at once is fine', () {
    for (final code in [
      'void a() { Navigator.pop(context); }',
      'void a() async { if (same) return Navigator.pop(context); await b(); }',
      'void a() async { await show(builder: (c) => B(tap: () => Navigator.pop(c, true))); }',
      'void a() async { await b(); leavePage(context); }',
      'void a() async { await b(); show(tap: () { Navigator.pop(context); }); }',
    ]) {
      expect(violations('lib/reader/page.dart', code), isEmpty, reason: code);
    }
  });
}
