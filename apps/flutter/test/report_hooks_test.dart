import 'dart:async';
import 'dart:ui';

import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/diagnostics/last_run.dart';
import 'package:wordperch_playground/data/diagnostics/reports.dart';
import 'package:wordperch_playground/data/diagnostics/store.dart';
import 'package:wordperch_playground/reader/diagnostics/hooks.dart';
import 'package:wordperch_playground/reader/diagnostics/tap_name.dart';
import 'package:wordperch_playground/ui/press.dart';

class _Quiet implements DeviceSystem {
  @override
  String get platform => 'android';
  @override
  Future<LastRun?> lastRun() async => null;
  @override
  Future<void> taken(int count) async {}
  @override
  void watch(void Function() more) {}
}

class CoverCard extends StatelessWidget {
  const CoverCard(this.label, {super.key});
  final String label;
  @override
  Widget build(BuildContext context) =>
      Press(label, () {}, const SizedBox(width: 90, height: 60));
}

void main() {
  late DeviceReports reports;
  late ReportHooks hooks;
  setUp(() {
    reports = DeviceReports(
      store: MemoryReports(),
      system: _Quiet(),
      version: '1',
      idle: () => hooks.idle(),
    );
    hooks = ReportHooks(reports);
  });
  tearDown(() => reports.dispose());

  testWidgets('errors are reported and still reach the console', (
    tester,
  ) async {
    final told = <Object>[];
    final before = FlutterError.onError;
    FlutterError.onError = (details) => told.add(details.exception);
    hooks.attach();
    FlutterError.reportError(
      FlutterErrorDetails(
        exception: StateError('a'),
        stack: StackTrace.current,
      ),
    );
    FlutterError.reportError(
      FlutterErrorDetails(exception: StateError('b'), silent: true),
    );
    expect(reports.waiting, 1);
    expect(told, hasLength(2));
    final handled = PlatformDispatcher.instance.onError!(
      ArgumentError('c'),
      StackTrace.current,
    );
    expect(handled, isFalse, reason: 'the engine still prints it');
    expect(reports.waiting, 2);
    hooks.detach();
    FlutterError.onError = before;
  });

  testWidgets('a tap is named by its control and never by a digit or field', (
    tester,
  ) async {
    await tester.pumpWidget(
      const MaterialApp(
        home: Material(
          child: Column(
            children: [
              CoverCard('Open The Salt Road'),
              CoverCard('7'),
              TextField(decoration: InputDecoration(labelText: 'Secret')),
              Text('Only words'),
            ],
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
    Tapped? at(Finder finder) => tappedAt(
      PointerUpEvent(
        position: tester.getCenter(finder),
        viewId: tester.view.viewId,
      ),
    );
    final cover = at(find.byType(CoverCard).first)!;
    expect(cover.label, 'Open The Salt Road');
    expect(cover.target, 'CoverCard');
    expect(at(find.byType(CoverCard).last)?.label, isNull);
    expect(at(find.byType(TextField))?.label, isNull);
    expect(at(find.text('Only words')), isNull);
  });

  testWidgets('touching, scrolling and turning a page hold everything back', (
    tester,
  ) async {
    var sent = 0;
    final api = Api(
      Uri.parse('https://books.test'),
      client: MockClient((_) async {
        sent++;
        return http.Response('{"recorded":true,"development":false}', 200);
      }),
      watch: reports,
    );
    addTearDown(api.close);
    hooks.attach();
    addTearDown(hooks.detach);
    await tester.pumpWidget(
      MaterialApp(
        home: PageView(
          children: const [Text('one'), Text('two'), Text('three')],
        ),
      ),
    );
    final turning = await tester.startGesture(const Offset(400, 300));
    expect(hooks.idle(), isFalse);
    await turning.moveBy(const Offset(-200, 0));
    await turning.moveBy(const Offset(-500, 0));
    await turning.up();
    expect(hooks.idle(), isFalse);
    unawaited(reports.signedIn(api, 'reader'));
    await tester.pumpAndSettle();
    expect(find.text('two'), findsOneWidget);
    expect(sent, 0);
    await reports.signedOut();
  });
}
