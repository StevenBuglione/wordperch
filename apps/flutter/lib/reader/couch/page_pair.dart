import 'package:material_ui/material_ui.dart';

import '../../domain/notebook/note_page.dart';
import '../../kit.dart';
import '../chapter_name.dart' show chapterSpoken;
import '../i18n/language.dart';
import 'panes.dart';
import 'rows.dart';

class CouchPair extends StatelessWidget {
  const CouchPair(this.pair, {required this.open, super.key});
  final NotePair pair;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.only(bottom: 36),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          ReadStep(
            Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 22,
              children: [
                text(pair.why, CouchText.name, height: 1.4),
                _side(context, pair.here),
                _side(context, pair.there),
              ],
            ),
          ),
          CouchRow(
            context.words.pagesPairThere,
            open,
            trailing: Icons.chevron_right,
          ),
        ],
      ),
    );
  }

  Widget _side(BuildContext context, PairSide side) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    spacing: 6,
    children: [
      text(side.quote, CouchText.name, book: true, height: 1.4),
      text(
        [
          side.bookTitle,
          ?chapterSpoken(context.words, side.chapter, null),
        ].join('  ·  '),
        CouchText.small,
        color: muted,
      ),
    ],
  );
}
