import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/kit.dart';
import 'package:wordperch_playground/reader/held_bar.dart';
import 'package:wordperch_playground/reader/held_book.dart';
import 'package:wordperch_playground/reader/held_catch_up.dart';
import 'package:wordperch_playground/reader/library_session.dart';

class PillPage extends StatelessWidget {
  PillPage(this.session, this.book, {this.about, super.key});
  static const pill = Key('pill');

  final LibrarySession session;
  final CatalogBook book;
  final opened = <Rect?>[];
  final chosen = <HeldMove>[];
  final closes = <VoidCallback?>[];
  final ValueNotifier<String>? about;
  final caughtUp = <String>[];

  @override
  Widget build(BuildContext context) {
    final words = Center(child: text('Chapter 4 · 12 min left', 13));
    return Scaffold(
      backgroundColor: Tones.of(context).raised,
      body: Stack(
        children: [
          Positioned.fill(
            child: Padding(
              padding: const EdgeInsets.fromLTRB(28, 130, 28, 0),
              child: text(
                'Mara traced the tide lines on the map, counting the hours. ' *
                    14,
                20,
                height: 1.5,
              ),
            ),
          ),
          Positioned(
            top: 59,
            left: 0,
            right: 0,
            child: Center(
              child: SizedBox(
                width: 210,
                height: 44,
                child: ListenableBuilder(
                  listenable: about ?? kAlwaysDismissedAnimation,
                  builder: (_, _) => HeldBar.below(
                    HeldBook.reading(
                      session,
                      book,
                      ReadingWay.focus,
                      lines: (_) => const [
                        ['Chapter 4, What the Pilot Knew'],
                        ['24% read', '12 min left in chapter'],
                        ['3 h 10 min in book'],
                      ],
                      changes: const AlwaysStoppedAnimation(0),
                      catchUp: switch (about) {
                        final about? => HeldCatchUp(
                          about.value,
                          () => caughtUp.add(about.value),
                        ),
                        null => null,
                      },
                    ),
                    margin: const EdgeInsets.symmetric(vertical: 9),
                    row: words,
                    bar: (_) => Padding(
                      padding: const EdgeInsets.symmetric(vertical: 9),
                      child: GlassSurface(key: pill, child: words),
                    ),
                    open: opened.add,
                    choose: chosen.add,
                    shown: closes.add,
                  ),
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
