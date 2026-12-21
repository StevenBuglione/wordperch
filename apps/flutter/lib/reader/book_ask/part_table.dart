import 'package:material_ui/material_ui.dart';

import '../../domain/answer_part.dart';
import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';

class PartTable extends StatefulWidget {
  const PartTable(this.part, {super.key});
  final AnswerPart part;
  @override
  State<PartTable> createState() => _PartTableState();
}

class _PartTableState extends State<PartTable> {
  int? column;
  bool down = false;
  @override
  Widget build(BuildContext context) {
    final p = widget.part;
    final tv = displayOf(context).couch;
    if (p.columns.isEmpty) return const SizedBox.shrink();
    return Table(
      columnWidths: const {0: FlexColumnWidth(1.6)},
      defaultVerticalAlignment: TableCellVerticalAlignment.middle,
      children: [
        TableRow(
          children: [
            for (final (i, label) in p.columns.indexed)
              Semantics(
                label: context.words.studySortBy(label),
                child: TextButton(
                  style: TextButton.styleFrom(
                    alignment: AlignmentDirectional.centerStart,
                    padding: const EdgeInsets.symmetric(horizontal: 4),
                    minimumSize: Size(0, tv ? 62 : 44),
                  ),
                  onPressed: () => setState(() {
                    down = column == i ? !down : p.numeric(i);
                    column = i;
                  }),
                  child: text(
                    column == i ? '$label ${down ? "↓" : "↑"}' : label,
                    tv ? 19 : 14,
                    bold: true,
                  ),
                ),
              ),
          ],
        ),
        for (final row in p.sorted(column, down))
          TableRow(
            children: [
              for (final i in p.columns.asMap().keys)
                Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 4,
                    vertical: 7,
                  ),
                  child: text(
                    row.elementAtOrNull(i) ?? '',
                    tv ? 20 : 15,
                    height: 1.35,
                  ),
                ),
            ],
          ),
      ],
    );
  }
}
