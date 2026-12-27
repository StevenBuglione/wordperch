import 'package:material_ui/material_ui.dart';

import '../../ui/adaptive.dart';
import '../front/late_row.dart';
import 'parts.dart';

typedef HomeSection = ({String id, Widget child, bool shelf});

class WideSections extends StatelessWidget {
  const WideSections(this.sections, {super.key});
  final List<HomeSection> sections;

  static double _between(BuildContext context) =>
      displayOf(context).short ? 38 : 50;

  List<Widget> _rows(double between) {
    final cards = [
      for (final section in sections)
        if (!section.shelf && section.child is! LateRow) section.child,
    ];
    var placed = 0;
    final rows = <Widget>[];
    for (final section in sections) {
      if (section.child is LateRow) {
        rows.add(section.child);
      } else if (section.shelf) {
        rows.add(_spaced(WideRow(section.child, bleeds: true), between));
      } else {
        if (placed.isEven) {
          rows.add(
            _spaced(SideBySide(cards.skip(placed).take(2).toList()), between),
          );
        }
        placed++;
      }
    }
    return rows;
  }

  static Widget alone(
    BuildContext context,
    Widget row, {
    required bool shelf,
  }) => _spaced(
    shelf ? WideRow(row, bleeds: true) : SideBySide([row]),
    _between(context),
  );

  static Widget _spaced(Widget child, double above) => Padding(
    padding: EdgeInsets.only(top: above),
    child: child,
  );

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: _rows(_between(context)),
  );
}

class HomeSpan extends StatelessWidget {
  const HomeSpan(this.child, {this.shelf = false, super.key});
  final Widget child;
  final bool shelf;

  @override
  Widget build(BuildContext context) => !displayOf(context).roomy
      ? child
      : shelf
      ? WideRow(child, bleeds: true)
      : SideBySide([child]);
}
