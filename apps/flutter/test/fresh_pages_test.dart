import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/settings/fresh.dart';

class _Part extends StatefulWidget {
  const _Part(this.looked);
  final VoidCallback looked;
  @override
  State<_Part> createState() => _PartState();
}

class _PartState extends State<_Part> with KeepsFresh<_Part> {
  @override
  Future<void> look() async => widget.looked();
  @override
  Widget build(BuildContext context) => const SizedBox();
}

void main() {
  testWidgets('an open server page looks again by itself', (tester) async {
    var looks = 0;
    await tester.pumpWidget(FreshScope(child: _Part(() => looks++)));
    expect(looks, 0);
    await tester.pump(FreshScope.pause);
    expect(looks, 1);

    void turn(List<AppLifecycleState> states) =>
        states.forEach(tester.binding.handleAppLifecycleStateChanged);
    turn(const [AppLifecycleState.inactive, AppLifecycleState.hidden]);
    await tester.pump(FreshScope.pause * 4);
    expect(looks, 1, reason: 'a page nobody sees stays quiet');
    turn(const [AppLifecycleState.inactive, AppLifecycleState.resumed]);
    await tester.pump();
    expect(looks, 2, reason: 'coming back looks at once');

    await tester.pumpWidget(const SizedBox());
    await tester.pump(FreshScope.pause * 2);
    expect(looks, 2);
  });

  testWidgets('every part of the page is asked, and only while it is there', (
    tester,
  ) async {
    final fresh = Freshness();
    final seen = <String>[];
    Widget page({required bool both}) => FreshScope(
      freshness: fresh,
      child: Column(
        children: [
          _Part(() => seen.add('first')),
          if (both) _Part(() => seen.add('second')),
        ],
      ),
    );
    await tester.pumpWidget(page(both: true));
    await fresh.pull();
    expect(seen, ['first', 'second']);
    await tester.pumpWidget(page(both: false));
    seen.clear();
    await fresh.pull();
    expect(seen, ['first']);
  });
}
