import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/native/server_field.dart';
import 'package:wordperch_playground/reader/server_step.dart';
import 'package:wordperch_playground/ui/couch/bands.dart';
import 'package:wordperch_playground/ui/couch/button.dart';
import 'package:wordperch_playground/ui/couch/grid.dart';
import 'package:wordperch_playground/ui/couch/lane.dart';
import 'package:wordperch_playground/ui/couch/resume_key.dart';
import 'package:wordperch_playground/ui/couch/standing.dart';
import 'package:wordperch_playground/ui/couch/tile.dart';

import 'support/couch.dart';

const _box = Lifted(child: SizedBox(width: 220, height: 200));

Widget _shelf(String name, {bool first = false}) => CouchBand(
  child: CouchShelf(
    memory: name,
    first: first,
    count: 20,
    width: 220,
    height: 200,
    name: (i) => '$name $i',
    open: (_) {},
    cell: (_, _) => _box,
  ),
);

Widget _page(List<Widget> slivers) =>
    CouchBands(child: CustomScrollView(slivers: slivers));

void main() {
  testWidgets('Down goes to what is below and keeps the column', (
    tester,
  ) async {
    final couch = await Couch.page(
      tester,
      _page([
        SliverList.list(
          children: [
            _shelf('A', first: true),
            Align(
              alignment: Alignment.centerRight,
              child: CouchBand(child: CouchButton('Sort', null, () {})),
            ),
            _shelf('B'),
            _shelf('C'),
          ],
        ),
      ]),
    );
    await couch.press(Remote.arrowRight, 3);
    expect(couch.focused, 'A 3');
    await couch.press(Remote.arrowDown);
    expect(couch.focused, 'Sort');
    await couch.press(Remote.arrowDown);
    expect(couch.focused, 'B 3');
    await couch.press(Remote.arrowDown);
    expect(couch.focused, 'C 3');
    await couch.press(Remote.arrowUp, 3);
    expect(couch.focused, 'A 3');
  });

  testWidgets('the end of a row nudges and stays', (tester) async {
    final couch = await Couch.page(
      tester,
      _page([SliverToBoxAdapter(child: _shelf('A', first: true))]),
    );
    final before = couch.place;
    final box = find.descendant(
      of: find.byType(Lifted).first,
      matching: find.byType(SizedBox),
    );
    final rest = tester.getTopLeft(box.first);
    await tester.sendKeyDownEvent(Remote.arrowLeft, platform: 'android');
    await tester.pump();
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 110));
    final during = tester.getTopLeft(box.first);
    await tester.sendKeyUpEvent(Remote.arrowLeft, platform: 'android');
    await couch.settle();
    expect(during.dx, lessThan(rest.dx - 2));
    expect(couch.focused, 'A 0');
    expect(couch.place, before);
  });

  testWidgets('a long grid pages by a screenful and a held key stays in line', (
    tester,
  ) async {
    final couch = await Couch.page(
      tester,
      _page([
        CouchGrid(
          memory: 'grid',
          first: true,
          count: 6300,
          columns: 7,
          height: 300,
          name: (i) => 'Book $i',
          open: (_) {},
          cell: (_, _) => _box,
        ),
      ]),
    );
    await couch.press(Remote.arrowRight, 5);
    await couch.press(Remote.pageDown);
    expect(couch.focused, 'Book ${5 + 14}');
    await couch.press(Remote.channelUp);
    expect(couch.focused, 'Book 5');
    await couch.hold(Remote.arrowDown, 700);
    await couch.settle();
    final far = int.parse(couch.focused.split(' ').last);
    expect(far, greaterThan(5));
    expect(far % 7, 5);
    expect(couch.place.bottom, lessThanOrEqualTo(1080));
    expect(couch.place.top, greaterThanOrEqualTo(0));
  });

  testWidgets('a short last row gives the column back', (tester) async {
    final couch = await Couch.page(
      tester,
      _page([
        CouchGrid(
          memory: 'short',
          first: true,
          count: 9,
          columns: 7,
          height: 300,
          name: (i) => 'Book $i',
          open: (_) {},
          cell: (_, _) => _box,
        ),
      ]),
    );
    await couch.press(Remote.arrowRight, 5);
    await couch.press(Remote.arrowDown);
    expect(couch.focused, 'Book 8');
    await couch.press(Remote.arrowUp);
    expect(couch.focused, 'Book 5');
  });

  testWidgets('the Play key asks for the current book from any page', (
    tester,
  ) async {
    var runs = 0;
    final couch = await Couch.page(
      tester,
      ResumeKey(() => runs++, child: CouchButton('Any', null, () {})),
    );
    await couch.press(Remote.mediaPlayPause);
    expect(runs, 1);
  });

  testWidgets('a page with something of its own to play has the Play key', (
    tester,
  ) async {
    var books = 0, films = 0;
    final couch = await Couch.page(
      tester,
      ResumeKey(() => books++, child: CouchButton('Any', null, () {})),
    );
    final navigator = tester.state<NavigatorState>(find.byType(Navigator));
    Route<void> page(Widget child) =>
        PageRouteBuilder(pageBuilder: (_, _, _) => child);
    navigator
        .push(
          page(ResumeKey(() => films++, child: CouchButton('A', null, () {}))),
        )
        .ignore();
    await tester.pumpAndSettle();
    await couch.press(Remote.mediaPlayPause);
    expect((books, films), (0, 1));
    navigator.push(page(CouchButton('Over it', null, () {}))).ignore();
    await tester.pumpAndSettle();
    await couch.press(Remote.mediaPlayPause);
    expect((books, films), (1, 1), reason: 'a page over the film is no film');
    navigator
      ..pop()
      ..pop();
    await tester.pumpAndSettle();
    await couch.press(Remote.mediaPlayPause);
    expect((books, films), (2, 1));
  });

  testWidgets('the screen reader is told what is focused', (tester) async {
    final handle = tester.ensureSemantics();
    await Couch.page(tester, CouchButton('Any', null, () {}, first: true));
    expect(
      tester.getSemantics(find.bySemanticsLabel('Any')),
      isSemantics(isButton: true, isFocusable: true, isFocused: true),
    );
    handle.dispose();
  });

  testWidgets('a row with a switch turns white with dark words', (
    tester,
  ) async {
    var on = false;
    final couch = await Couch.page(
      tester,
      StatefulBuilder(
        builder: (context, set) => Column(
          children: [
            CouchTile(
              'Reduce motion',
              () => set(() => on = !on),
              trailing: CouchSwitch(on),
              on: on,
              first: true,
            ),
            CouchTile('Text size', () {}),
          ],
        ),
      ),
    );
    Color words(String said) => tester
        .renderObject<RenderParagraph>(find.text(said))
        .text
        .style!
        .color!;
    expect(couch.lit.single, startsWith('Reduce motion'));
    expect(words('Reduce motion').computeLuminance(), lessThan(.2));
    expect(words('Text size').computeLuminance(), greaterThan(.6));
    await couch.press(Remote.select);
    expect(on, isTrue);
  });

  testWidgets('the address is focused, high, and Continue waits for it', (
    tester,
  ) async {
    final typed = TextEditingController();
    addTearDown(typed.dispose);
    var sent = 0;
    final couch = await Couch.page(
      tester,
      ServerStep(
        tv: true,
        title: 'Connect',
        body: 'Body',
        typed: typed,
        content: ServerField(typed, tv: true, go: () => sent++),
        button: 'Continue',
        submit: () => sent++,
      ),
    );
    final field = couch.focused;
    expect(field, isNot('Continue'));
    expect(couch.place.bottom, lessThan(560));
    await couch.press(Remote.arrowDown);
    expect(couch.focused, field);
    await couch.press(Remote.select);
    await tester.enterText(find.byType(TextField), 'books.example.com');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await couch.settle();
    expect(sent, 1);
    await couch.press(Remote.arrowDown);
    expect(couch.focused, 'Continue');
  });
}
