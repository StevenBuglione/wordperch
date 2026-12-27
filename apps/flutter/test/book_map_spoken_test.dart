import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/notebook_visuals/book_map.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/notebook/visual_words.dart';
import 'package:wordperch_playground/ui/cover_tint.dart';
import 'package:wordperch_playground/ui/notebook/visuals/book_map_view.dart';

const _tint = CoverTint(Color(0xff27506e), Color(0xff6e4327), false);

final _map = BookMap(
  const [
    MapThing(
      id: 'mara',
      name: 'Mara',
      kind: ThingKind.person,
      moments: [
        ThingMoment(1, 'Keeps the lamp.'),
        ThingMoment(3, 'Leaves the harbour.'),
      ],
    ),
    MapThing(
      id: 'jory',
      name: 'Jory Vale',
      kind: ThingKind.person,
      moments: [ThingMoment(1, 'Rings the ferry bell.')],
    ),
    MapThing(
      id: 'wall',
      name: 'The sea wall',
      kind: ThingKind.place,
      moments: [ThingMoment(2, 'Moves a little every year.')],
    ),
  ],
  const [
    MapTie('mara', 'jory', [TieMoment(1, 'trusts'), TieMoment(3, 'forgives')]),
    MapTie('mara', 'wall', [TieMoment(2, 'measures')]),
  ],
);

void main() {
  testWidgets('everything on the map is read as a list, chapter by chapter', (
    tester,
  ) async {
    final spoken = tester.ensureSemantics();
    late ReaderNotebookCopy words;
    await tester.pumpWidget(
      MaterialApp(
        home: Material(
          child: Builder(
            builder: (context) {
              words = ReaderNotebookCopy(context.words);
              return ListView(
                children: [BookMapView(map: _map, tint: _tint, copy: words)],
              );
            },
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();

    List<String> read() {
      final map = tester.getSemantics(find.bySemanticsLabel(words.openMap));
      final things = <SemanticsNode>[];
      map.visitChildren((node) {
        things.add(node);
        return true;
      });
      things.sort((a, b) => a.sortKey!.compareTo(b.sortKey!));
      expect(
        things.every(
          (node) =>
              node.getSemanticsData().hasAction(SemanticsAction.tap) &&
              node.getSemanticsData().flagsCollection.isButton,
        ),
        isTrue,
      );
      return [for (final node in things) node.label];
    }

    Future<void> turn(SemanticsAction way) async {
      final slider = tester.getSemantics(
        find.bySemanticsLabel(words.chapterSlider),
      );
      tester.semantics.performAction(
        find.semantics.byLabel(words.chapterSlider),
        way,
      );
      expect(slider.getSemanticsData().flagsCollection.isSlider, isTrue);
      await tester.pumpAndSettle();
    }

    final last = read();
    expect(last, hasLength(3));
    expect(last.first, startsWith('Mara'));
    expect(last.first, contains('Leaves the harbour.'));
    expect(last.first, contains(words.relation('forgives', 'Jory Vale')));
    expect(last.first, contains(words.relation('measures', 'The sea wall')));

    await turn(SemanticsAction.decrease);
    await turn(SemanticsAction.decrease);
    final first = read();
    expect(first, hasLength(2), reason: 'the wall is not in the story yet');
    expect(first.join(), isNot(contains('The sea wall')));
    expect(first.first, contains('Keeps the lamp.'));
    expect(first.first, contains(words.relation('trusts', 'Jory Vale')));

    await turn(SemanticsAction.increase);
    final second = read();
    expect(second, hasLength(3));
    expect(second.join(), contains('Moves a little every year.'));

    tester.semantics.tap(
      find.semantics.byLabel(RegExp('^Jory Vale.*Rings the ferry bell')).first,
    );
    await tester.pumpAndSettle();
    expect(
      find.bySemanticsLabel(RegExp('^Jory Vale.*Rings the ferry bell')),
      findsNWidgets(2),
      reason: 'the card below reads what was chosen',
    );
    spoken.dispose();
  });
}
