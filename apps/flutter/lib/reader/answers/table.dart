import 'package:markdown/markdown.dart' as md;
import 'package:material_ui/material_ui.dart';

import '../../domain/answer_table.dart';
import 'prose.dart';

class AnswerTable extends StatelessWidget {
  AnswerTable(this.set, md.Element table, {super.key})
    : rows = [
        for (final part in (table.children ?? const []).whereType<md.Element>())
          for (final row in (part.children ?? const []).whereType<md.Element>())
            [
              for (final cell
                  in (row.children ?? const <md.Node>[])
                      .whereType<md.Element>())
                (cell, _drawn(set, cell)),
            ],
      ];
  final ProseSetter set;
  final List<List<(md.Element, Widget)>> rows;

  static Widget _drawn(ProseSetter set, md.Element cell) => set.line(
    cell.children ?? const [],
    cell.tag == 'th' ? set.look.label : set.look.cell,
    folds: false,
  );

  bool _fits(BuildContext context, double room) {
    final widths = <double>[];
    for (final row in rows.take(2)) {
      for (final (column, (cell, _)) in row.indexed) {
        final longest = cell.textContent
            .split(RegExp(r'\s+'))
            .fold('', (a, b) => a.length >= b.length ? a : b);
        final whole = cell.textContent.length <= 14
            ? cell.textContent
            : longest;
        final painter = TextPainter(
          text: TextSpan(text: whole, style: set.look.cell),
          textDirection: Directionality.of(context),
          textScaler: MediaQuery.textScalerOf(context),
        )..layout();
        if (column == widths.length) widths.add(0);
        widths[column] = widest([widths[column], painter.width + 1]);
        painter.dispose();
      }
    }
    return tableFits(widths, gap: 14, room: room);
  }

  @override
  Widget build(BuildContext context) => rows.isEmpty
      ? const SizedBox.shrink()
      : LayoutBuilder(
          builder: (context, box) =>
              rows.length < 2 || _fits(context, box.maxWidth)
              ? _grid(context)
              : _listed(context),
        );

  Widget _grid(BuildContext context) {
    final rule = BorderSide(
      color: set.look.ink.withValues(alpha: .13),
      width: .8,
    );
    final columns = rows.first.length;
    return Table(
      columnWidths: {
        for (var i = 0; i < columns; i++)
          i: i == 0 && columns > 2
              ? const IntrinsicColumnWidth()
              : const FlexColumnWidth(),
      },
      border: TableBorder(horizontalInside: rule),
      children: [
        for (final row in rows)
          TableRow(
            children: [
              for (final (column, (cell, drawn)) in row.indexed)
                Padding(
                  padding: EdgeInsetsDirectional.fromSTEB(
                    0,
                    cell.tag == 'th' ? 2 : 10,
                    column == columns - 1 ? 0 : 14,
                    cell.tag == 'th' ? 8 : 10,
                  ),
                  child: column == 0 && cell.tag != 'th' && columns > 2
                      ? DefaultTextStyle.merge(
                          style: TextStyle(color: set.look.quiet),
                          child: drawn,
                        )
                      : drawn,
                ),
            ],
          ),
      ],
    );
  }

  Widget _listed(BuildContext context) {
    final groups = readableTable(
      rows.first,
      rows.sublist(1),
      (cell) => cell.$1.textContent,
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 18,
      children: [
        for (final group in groups)
          Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: 4,
            children: [
              if (group.name case final name?)
                Semantics(
                  header: true,
                  child: Text(name.$1.textContent, style: set.look.small),
                ),
              for (final entry in group.entries)
                for (final (:label, :value) in entry)
                  MergeSemantics(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        if (label != null)
                          Text(label.$1.textContent, style: set.look.label),
                        value.$2,
                      ],
                    ),
                  ),
            ],
          ),
      ],
    );
  }
}
