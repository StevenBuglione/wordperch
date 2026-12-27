import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import 'parts.dart';

typedef FoundPart = ({double weight, Widget child});

class FoundColumns extends StatelessWidget {
  const FoundColumns(this.parts, {this.last, super.key});
  final List<FoundPart> parts;
  final Widget? last;

  static const _least = 340.0, _gap = 8.0, _apart = 34.0;

  List<List<FoundPart>> _placed(int across) {
    final columns = [for (var i = 0; i < across; i++) <FoundPart>[]];
    final heights = List.filled(across, .0);
    for (final part in parts) {
      var at = 0;
      for (var i = 1; i < across; i++) {
        if (heights[i] < heights[at]) at = i;
      }
      columns[at].add(part);
      heights[at] += part.weight;
    }
    if (last case final ask?) columns.first.add((weight: 1, child: ask));
    return columns;
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final scale = MediaQuery.textScalerOf(context).scale(17) / 17;
      final across = ((box.maxWidth + _gap) / (_least * scale + _gap))
          .floor()
          .clamp(1, parts.length.clamp(1, 3));
      final columns = Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: _gap,
        children: [
          for (final column in _placed(across))
            Expanded(
              child: FocusTraversalGroup(
                child: Measured(
                  Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      for (final (i, part) in column.indexed) ...[
                        if (i > 0) gap(_apart),
                        part.child,
                      ],
                    ],
                  ),
                ),
              ),
            ),
        ],
      );
      if (across > 1) return columns;
      return Align(
        alignment: AlignmentDirectional.topStart,
        child: ConstrainedBox(
          constraints: BoxConstraints(maxWidth: Abreast.alone * scale),
          child: columns,
        ),
      );
    },
  );
}
