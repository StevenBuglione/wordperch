import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/couch/notice.dart';

void main() {
  Future<BuildContext> app(WidgetTester tester, String name) async {
    late BuildContext page;
    await tester.pumpWidget(
      MaterialApp(
        key: ValueKey(name),
        home: Builder(
          builder: (context) {
            page = context;
            return const SizedBox();
          },
        ),
      ),
    );
    return page;
  }

  testWidgets('a notice still comes after the whole app was replaced', (
    tester,
  ) async {
    showCouchNotice(await app(tester, 'one'), 'Added to Evenings');
    await tester.pump(const Duration(seconds: 1));
    expect(find.text('Added to Evenings'), findsOneWidget);
    final next = await app(tester, 'two');
    expect(find.text('Added to Evenings'), findsNothing);
    showCouchNotice(next, 'Undone');
    await tester.pump(const Duration(seconds: 1));
    expect(find.text('Undone'), findsOneWidget);
    await tester.pump(CouchNotice.lasts);
    await tester.pumpAndSettle();
    expect(find.text('Undone'), findsNothing);
  });
}
