import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/app_lock.dart';
import 'package:wordperch_playground/reader/lock/gate.dart';
import 'package:wordperch_playground/reader/lock/lock_screen.dart';
import 'package:wordperch_playground/reader/lock/password_entry.dart';

import 'support/lock.dart';

class _Page extends StatefulWidget {
  const _Page(this.built);
  final VoidCallback built;
  @override
  State<_Page> createState() => _PageState();
}

class _PageState extends State<_Page> {
  final note = TextEditingController();
  @override
  void initState() {
    super.initState();
    widget.built();
  }

  @override
  void dispose() {
    note.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    body: Column(
      children: [
        const Text('Chapter One'),
        TextField(controller: note),
        TextButton(
          onPressed: () => showDialog<void>(
            context: context,
            builder: (_) => const AlertDialog(content: Text('Private note')),
          ),
          child: const Text('Open note'),
        ),
      ],
    ),
  );
}

void main() {
  late LockFixture f;
  var built = 0, erased = 0;

  Future<void> show(WidgetTester tester) async {
    tester.view.physicalSize = const Size(390, 844);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      AppLockGate(
        keeper: f.keeper,
        erase: () async {
          erased++;
          f.vault.values.clear();
        },
        app: (_) => MaterialApp(home: _Page(() => built++)),
      ),
    );
    await tester.pumpAndSettle();
  }

  Future<void> state(
    WidgetTester tester,
    List<AppLifecycleState> states,
  ) async {
    for (final value in states) {
      tester.binding.handleAppLifecycleStateChanged(value);
    }
    await tester.pump();
    await tester.pumpAndSettle();
  }

  const leaving = [
    AppLifecycleState.inactive,
    AppLifecycleState.hidden,
    AppLifecycleState.paused,
  ];
  const returning = [
    AppLifecycleState.hidden,
    AppLifecycleState.inactive,
    AppLifecycleState.resumed,
  ];

  Future<void> password(WidgetTester tester, String digits) async {
    tester
        .state<PasswordEntryState>(find.byType(PasswordEntry))
        .widget
        .entered(digits);
    await tester.pumpAndSettle();
  }

  setUp(() {
    f = LockFixture();
    built = erased = 0;
  });

  testWidgets('Nothing is built until the app is unlocked', (tester) async {
    await f.locked();
    f.keeper = await _fresh(f);
    await show(tester);
    expect(built, 0);
    expect(find.byType(LockScreen), findsOneWidget);
    expect(find.text('Chapter One', skipOffstage: false), findsNothing);
    await password(tester, '000000');
    expect(built, 0);
    f.phone.time += const Duration(minutes: 1);
    await password(tester, '246810');
    expect(built, 1);
    expect(find.text('Chapter One'), findsOneWidget);
    expect(find.byType(LockScreen), findsNothing);
  });

  testWidgets('Locking covers dialogs and keeps unfinished work', (
    tester,
  ) async {
    final semantics = tester.ensureSemantics();
    await f.locked(always: true);
    f.keeper = await _fresh(f);
    await show(tester);
    await password(tester, '246810');
    await tester.enterText(find.byType(TextField), 'Half a thought');
    await tester.tap(find.text('Open note'));
    await tester.pumpAndSettle();
    expect(find.text('Private note'), findsOneWidget);

    await state(tester, leaving);
    f.phone.calls.clear();
    await state(tester, returning);
    expect(f.phone.calls, contains('reveal'));
    expect(find.byType(LockScreen), findsOneWidget);
    expect(find.text('Private note'), findsNothing);
    expect(find.text('Chapter One'), findsNothing);
    expect(find.semantics.byLabel('Private note'), findsNothing);
    expect(find.semantics.byLabel('Chapter One'), findsNothing);
    final focused = FocusManager.instance.primaryFocus?.context;
    expect(focused?.findAncestorWidgetOfExactType<_Page>(), null);

    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();
    expect(f.phone.calls, contains('leave'));

    await password(tester, '246810');
    expect(built, 1);
    expect(find.text('Private note'), findsOneWidget);
    await tester.tapAt(const Offset(5, 5));
    await tester.pumpAndSettle();
    expect(find.text('Half a thought'), findsOneWidget);
    semantics.dispose();
  });

  testWidgets('A short absence comes back as it was', (tester) async {
    await f.locked();
    f.keeper = await _fresh(f);
    await show(tester);
    await password(tester, '246810');
    await state(tester, leaving);
    f.phone.time += const Duration(minutes: 1);
    await state(tester, returning);
    expect(find.text('Chapter One'), findsOneWidget);
    await state(tester, leaving);
    f.phone.time += const Duration(minutes: 5);
    await state(tester, returning);
    expect(find.text('Chapter One'), findsNothing);
    expect(find.byType(LockScreen), findsOneWidget);
  });

  testWidgets('Face ID starts once and its prompt never loops', (tester) async {
    await f.locked(face: true, always: true);
    f.keeper = await _fresh(f);
    f.biometrics.matches = false;
    f.biometrics.during = () async {
      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    };
    await show(tester);
    expect(f.biometrics.prompts, 1);
    await state(tester, [
      AppLifecycleState.inactive,
      AppLifecycleState.resumed,
    ]);
    expect(f.biometrics.prompts, 1);
    f.biometrics.matches = true;
    await state(tester, leaving);
    expect(f.biometrics.prompts, 1);
    await state(tester, returning);
    expect(f.biometrics.prompts, 2);
    expect(find.text('Chapter One'), findsOneWidget);
  });

  testWidgets('A forgotten password names what would be lost first', (
    tester,
  ) async {
    await f.locked();
    f.keeper = await _fresh(f);
    f.phone.waiting = {
      'notes.waiting.one': '[{"id":"a"},{"id":"b"}]',
      'notebook.unsent.one': '["p"]',
      'chat.drafts.https://one.example.reader.1': '{"a":{"text":"Why?"}}',
    };
    await show(tester);
    await tester.tap(find.text('Forgot password?'));
    await tester.pumpAndSettle();
    for (final lost in [
      '2 changes to your notes',
      '1 notebook page',
      '1 chat message you were writing',
    ]) {
      expect(find.textContaining(lost), findsOneWidget);
    }
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();
    expect(erased, 0);
    expect(built, 0);
    await tester.tap(find.text('Forgot password?'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Sign out'));
    await tester.pumpAndSettle();
    expect(erased, 1);
    expect(built, 1);
    expect(f.keeper.on, false);
    expect(find.text('Chapter One'), findsOneWidget);
  });
}

Future<AppLockKeeper> _fresh(LockFixture f) async =>
    AppLockKeeper(f.vault, f.phone, f.biometrics);
