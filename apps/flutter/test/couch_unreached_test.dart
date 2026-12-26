import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/reach.dart';
import 'package:wordperch_playground/domain/barrier.dart';
import 'package:wordperch_playground/reader/front/couch/unreached.dart';

import 'support/couch.dart';

class _Reach implements Reach {
  Barrier? now;
  int tailscale = 0, store = 0, network = 0;
  final heard = <void Function()>{};
  @override
  Future<Barrier?> barrier(Uri server) async => now;
  @override
  Future<void> openTailscale() async => tailscale++;
  @override
  Future<void> openStore() async => store++;
  @override
  Future<void> openNetwork() async => network++;
  @override
  void Function() listen(void Function() changed) {
    heard.add(changed);
    return () => heard.remove(changed);
  }

  void changed() {
    for (final one in heard.toList()) {
      one();
    }
  }
}

void main() {
  late _Reach reach;
  late bool answers;
  late int asked, carriedOn;
  late Api api;
  setUp(() {
    reach = _Reach();
    answers = false;
    asked = carriedOn = 0;
    api = Api(
      Uri.parse('https://books.tail1234.ts.net'),
      isDisplay: true,
      client: MockClient((request) async {
        asked++;
        if (!answers) throw http.ClientException('no route');
        return http.Response('{}', 200);
      }),
    );
  });

  Future<Couch> show(
    WidgetTester tester, {
    Object error = const ApiFailure(0, 'network'),
    VoidCallback? other,
  }) => Couch.page(
    tester,
    CouchFailure(api, error, () => carriedOn++, other: other, reach: reach),
  );

  testWidgets('Tailscale off is said plainly and one press opens it', (
    tester,
  ) async {
    reach.now = Barrier.tailscaleOff;
    await show(tester);
    expect(find.text('Tailscale isn’t connected'), findsOneWidget);
    expect(find.textContaining('ts.net'), findsNothing);
    await tester.sendKeyEvent(LogicalKeyboardKey.select);
    expect((reach.tailscale, reach.network), (1, 0));
    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('one press opens the store or the network settings', (
    tester,
  ) async {
    for (final (barrier, title, button) in [
      (Barrier.tailscaleMissing, 'Tailscale isn’t on this TV', 'Get Tailscale'),
      (Barrier.offline, 'This TV isn’t connected', 'Network settings'),
    ]) {
      reach.now = barrier;
      await show(tester);
      expect(find.text(title), findsOneWidget);
      expect(find.text(button), findsOneWidget);
      await tester.sendKeyEvent(LogicalKeyboardKey.select);
      await tester.pumpWidget(const SizedBox());
    }
    expect((reach.tailscale, reach.store, reach.network), (0, 1, 1));
  });

  testWidgets('without a store only the words and the way out stay', (
    tester,
  ) async {
    reach.now = Barrier.tailscaleNoStore;
    var changed = 0;
    await show(tester, other: () => changed++);
    expect(find.text('Tailscale isn’t on this TV'), findsOneWidget);
    expect(find.text('Get Tailscale'), findsNothing);
    expect(find.text('Try again'), findsNothing);
    await tester.sendKeyEvent(LogicalKeyboardKey.select);
    expect(changed, 1);
    await show(tester);
    await tester.sendKeyEvent(LogicalKeyboardKey.select);
    expect(find.text('Try again'), findsOneWidget);
    expect(carriedOn, 1);
    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('it goes on by itself once the server answers', (tester) async {
    reach.now = Barrier.tailscaleOff;
    await show(tester);
    await tester.pump(const Duration(seconds: 6));
    expect(asked, greaterThan(0));
    expect(carriedOn, 0);
    answers = true;
    reach
      ..now = null
      ..changed();
    await tester.pump();
    await tester.pump();
    expect(carriedOn, 1);
    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('coming back from another app looks at once', (tester) async {
    reach.now = Barrier.tailscaleOff;
    await show(tester);
    answers = true;
    for (final state in [
      AppLifecycleState.inactive,
      AppLifecycleState.hidden,
      AppLifecycleState.paused,
      AppLifecycleState.hidden,
      AppLifecycleState.inactive,
      AppLifecycleState.resumed,
    ]) {
      tester.binding.handleAppLifecycleStateChanged(state);
    }
    await tester.pump();
    await tester.pump();
    expect(carriedOn, 1);
    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('an unknown reason keeps the usual words and still retries', (
    tester,
  ) async {
    await show(tester);
    expect(find.text('Can’t reach your server'), findsOneWidget);
    expect(find.text('Try again'), findsOneWidget);
    answers = true;
    await tester.pump(const Duration(seconds: 3));
    await tester.pump();
    expect(carriedOn, 1);
    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('a server that answered with a reason keeps its own words', (
    tester,
  ) async {
    reach.now = Barrier.offline;
    await show(tester, error: const ApiFailure(502, 'upstream_unavailable'));
    expect(
      find.text('The library is offline. Try again in a moment.'),
      findsOneWidget,
    );
    await tester.pump(const Duration(seconds: 20));
    expect(asked, 0);
  });

  testWidgets('a start that hangs explains itself and then goes on', (
    tester,
  ) async {
    reach.now = Barrier.tailscaleOff;
    Couch.screen(tester);
    await Couch.page(
      tester,
      Unreached(api, () => carriedOn++, reach: reach, asking: true),
    );
    expect(find.text('Tailscale isn’t connected'), findsNothing);
    await tester.pump(Unreached.late);
    await tester.pump();
    expect(find.text('Tailscale isn’t connected'), findsOneWidget);
    expect(asked, 0);
    reach
      ..now = null
      ..changed();
    await tester.pump();
    await tester.pump();
    expect(carriedOn, 1);
    await tester.pumpWidget(const SizedBox());
  });
}
