import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/settings/heading.dart';

void main() {
  for (final (name, screen, scale) in [
    ('a phone', const Size(402, 874), 1.0),
    ('a phone with large text', const Size(402, 874), 2.0),
    ('a phone on its side', const Size(874, 402), 1.0),
  ]) {
    testWidgets('a page starts below its title and runs to the top on $name', (
      tester,
    ) async {
      tester.view.physicalSize = screen;
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      await tester.pumpWidget(
        MaterialApp(
          home: MediaQuery(
            data: MediaQueryData(
              size: screen,
              padding: const EdgeInsets.only(top: 59, bottom: 34),
              textScaler: TextScaler.linear(scale),
            ),
            child: Subpage.flowing(
              (_) => 'Models and privacy',
              (context) => ListView(
                padding: flowInsets(context, const EdgeInsets.all(20)),
                children: [
                  for (var i = 0; i < 40; i++)
                    SizedBox(height: 60, child: Text('Row $i')),
                ],
              ),
            ),
          ),
        ),
      );
      final heading = tester.getRect(find.byType(SettingsHeading));
      expect(
        tester.getRect(find.text('Row 0')).top,
        moreOrLessEquals(heading.bottom + 20),
      );
      final page = tester.getRect(find.byType(ListView));
      expect((page.top, page.bottom), (0, screen.height));

      tester.state<ScrollableState>(find.byType(Scrollable).first).position
        ..jumpTo(9999)
        ..jumpTo(
          tester
              .state<ScrollableState>(find.byType(Scrollable).first)
              .position
              .maxScrollExtent,
        );
      await tester.pump();
      expect(
        tester.getRect(find.text('Row 39')).top + 60,
        moreOrLessEquals(screen.height - 34 - 20),
      );
    });
  }
}
