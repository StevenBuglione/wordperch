import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/front/couch/shelved.dart';

import 'support/couch.dart';
import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a long name is whole at the largest size and keeps its place', (
    tester,
  ) async {
    tester.platformDispatcher.textScaleFactorTestValue = 1.3;
    addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
    const look = ShelvedLook.authors;
    late double room;
    await Couch.page(
      tester,
      Align(
        alignment: Alignment.topLeft,
        child: Builder(
          builder: (context) {
            room = look.extent(context) + look.between(context);
            return SizedBox(
              width: ShelvedLook.wide,
              height: look.extent(context),
              child: const Shelved(
                look,
                title: 'Francesca Hodgson Bennett',
                note: '12 books',
                child: SizedBox(),
              ),
            );
          },
        ),
      ),
    );
    final name = tester.renderObject<RenderParagraph>(
      find.text('Francesca Hodgson Bennett'),
    );
    expect(name.didExceedMaxLines, isFalse);
    final note = tester.renderObject<RenderBox>(find.text('12 books'));
    final top = tester.renderObject<RenderBox>(find.byType(Shelved));
    final low = note.localToGlobal(
      note.size.bottomLeft(Offset.zero),
      ancestor: top,
    );
    expect(low.dy, lessThan(room));
  });
}
