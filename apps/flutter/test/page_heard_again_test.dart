import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/settings/route.dart';

List<String> heard(WidgetTester tester) {
  final labels = <String>[];
  bool listen(SemanticsNode node) {
    if (node.label.isNotEmpty) labels.add(node.label);
    node.visitChildren(listen);
    return true;
  }

  final view = tester.binding.renderViews.first;
  listen(view.owner!.semanticsOwner!.rootSemanticsNode!);
  return labels;
}

void main() {
  for (final reduced in [false, true]) {
    testWidgets(
      'a page is heard again when the settings above it close, '
      '${reduced ? 'without' : 'with'} motion',
      variant: TargetPlatformVariant.all(),
      (tester) async {
        final handle = tester.ensureSemantics();
        await tester.pumpWidget(
          const MaterialApp(home: Scaffold(body: Text('Sign in'))),
        );
        final start = tester.element(find.text('Sign in'));
        final navigator = Navigator.of(start);
        showPage<void>(
          start,
          const Scaffold(body: Text('Your server')),
        ).ignore();
        await tester.pumpAndSettle();
        for (final name in ['Advanced', 'Custom plugins']) {
          navigator
              .push(
                SettingsDetail<void>(
                  title: name,
                  sheet: false,
                  reduced: reduced,
                  builder: (_) => Scaffold(body: Text(name)),
                ),
              )
              .ignore();
          await tester.pumpAndSettle();
          expect(heard(tester), [name]);
        }
        for (final name in ['Advanced', 'Your server']) {
          navigator.pop();
          await tester.pumpAndSettle();
          expect(heard(tester), [name]);
        }
        expect(tester.takeException(), isNull);
        handle.dispose();
      },
    );
  }
}
