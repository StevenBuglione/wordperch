import 'package:material_ui/material_ui.dart';

import 'parts.dart';

typedef HomeSection = ({String id, Widget child, bool shelf});

class WideSections extends StatelessWidget {
  const WideSections(this.sections, {super.key});
  final List<HomeSection> sections;

  static const _between = 50.0, _week = 400.0;

  List<Widget> _rows() {
    final cards = [
      for (final section in sections)
        if (!section.shelf) _sized(section),
    ];
    var placed = 0;
    final rows = <Widget>[];
    for (final section in sections) {
      if (section.shelf) {
        rows.add(
          _spaced(
            WideRow(section.child, bleeds: true),
            section.id == 'personal' ? 0 : _between,
          ),
        );
      } else {
        if (placed.isEven) {
          rows.add(
            _spaced(SideBySide(cards.skip(placed).take(2).toList()), _between),
          );
        }
        placed++;
      }
    }
    return rows;
  }

  static Widget _sized(HomeSection section) => section.id == 'week'
      ? Align(
          alignment: AlignmentDirectional.topStart,
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: _week),
            child: section.child,
          ),
        )
      : section.child;

  static Widget _spaced(Widget child, double above) => Padding(
    padding: EdgeInsets.only(top: above),
    child: child,
  );

  @override
  Widget build(BuildContext context) =>
      Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: _rows());
}
