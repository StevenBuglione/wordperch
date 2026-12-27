import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/glass_pane.dart';

import 'support/glass_places.dart';

void main() {
  Widget glass([Widget? child]) => SizedBox.square(
    dimension: 100,
    child: GlassPane(
      shapes: (size) => [GlassShape(Offset.zero & size, 20)],
      child: child,
    ),
  );

  Future<List<String>> found(WidgetTester tester, Widget page) async {
    await tester.pumpWidget(
      Directionality(textDirection: TextDirection.ltr, child: page),
    );
    return misplacedGlass(tester).toList();
  }

  testWidgets('glass that scrolls or lies on glass is found', (tester) async {
    expect(await found(tester, Center(child: glass())), isEmpty);
    expect(await found(tester, ListView(children: [glass()])), [
      startsWith('glass in a list'),
    ]);
    expect(await found(tester, SingleChildScrollView(child: glass())), [
      startsWith('glass in a list'),
    ]);
    expect(await found(tester, Center(child: glass(Center(child: glass())))), [
      startsWith('glass on glass'),
    ]);
    expect(
      await found(
        tester,
        CustomScrollView(slivers: [PinnedHeaderSliver(child: glass())]),
      ),
      isEmpty,
    );
  });
}
