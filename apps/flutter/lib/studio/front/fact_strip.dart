import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import 'books.dart';
import 'groups.dart';
import 'lives.dart';
import 'pieces.dart';

typedef FactCell = ({String label, String value, String note});

FactCell _cell(String label, String value, [String note = '']) =>
    (label: label, value: value, note: note);

String _hours(int minutes) => '${(minutes / 60).round()} hr';

String _reading(List<FrontBook> books) {
  final total = books.fold(0, (sum, b) => sum + b.minutes);
  return books.every((b) => b.timed) && total >= 60 ? _hours(total) : '';
}

String _ahead(List<FrontBook> books) {
  if (books.every((b) => b.state == Shelved.unread)) return '';
  final left = books.fold(
    0,
    (sum, b) => sum + (b.state == Shelved.finished ? 0 : b.left ?? b.minutes),
  );
  return left == 0 ? 'All read' : '${_hours(left)} left';
}

List<FactCell> _known(List<FactCell> cells) => [
  for (final cell in cells)
    if (cell.value.isNotEmpty) cell,
];

abstract final class SeriesFacts {
  static List<FactCell> of(FrontSeries series) {
    final whole = series.ordered.length;
    final held = series.ordered.where((v) => v.book != null).length;
    final rated = series.volumes.where((v) => v.book?.rating != null);
    return _known([
      _cell(
        'Books',
        '${held < whole ? whole : series.books.length}',
        held < whole ? '$held on your shelf' : '',
      ),
      _cell('Reading time', _reading(series.books), _ahead(series.books)),
      _cell('Written', series.years),
      _cell('Genre', series.genre),
      if (rated.isNotEmpty)
        _cell('Your rating', rated.last.book!.rating!, rated.last.label),
      _cell('Language', series.language),
    ]);
  }
}

abstract final class AuthorFacts {
  static List<FactCell> of(FrontAuthor author) {
    final life = lives[author.name];
    return _known([
      _cell('Lived', life?.years ?? '', life?.from ?? ''),
      _cell('Reading time', _reading(author.books), _ahead(author.books)),
      _cell('Language', life?.languages ?? ''),
    ]);
  }
}

class FactStrip extends StatelessWidget {
  const FactStrip(this.cells, {super.key});
  final List<FactCell> cells;

  @override
  Widget build(BuildContext context) => MediaQuery.withClampedTextScaling(
    maxScaleFactor: 1.5,
    child: Builder(
      builder: (context) => SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        clipBehavior: Clip.none,
        padding: const EdgeInsets.symmetric(horizontal: pageEdge),
        child: IntrinsicHeight(
          child: Row(
            children: [
              for (final (i, cell) in cells.indexed) ...[
                if (i > 0)
                  VerticalDivider(
                    width: 29,
                    thickness: .6,
                    indent: 6,
                    endIndent: 6,
                    color: Tones.of(context).ink.withValues(alpha: .2),
                  ),
                _face(context, cell),
              ],
            ],
          ),
        ),
      ),
    ),
  );

  Widget _face(BuildContext context, FactCell cell) => MergeSemantics(
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(cell.label, 13, color: quietOnTint(context), tracking: -.05),
        gap(2),
        text(cell.value, 20, weight: FontWeight.w600, tracking: -.45),
        if (cell.note.isNotEmpty) ...[
          gap(1),
          text(cell.note, 13, color: quietOnTint(context), tracking: -.05),
        ],
      ],
    ),
  );
}
