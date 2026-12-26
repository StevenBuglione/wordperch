import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import 'parts.dart';

class WideLibrary extends StatelessWidget {
  const WideLibrary({
    required this.tiles,
    required this.series,
    this.films,
    required this.names,
    required this.books,
    super.key,
  });
  final Widget tiles;
  final Widget? series, films;
  final List<Widget> names;
  final Widget Function(int across) books;

  static int across(double width) => (width / 158).floor().clamp(4, 12);

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      gap(14),
      WideRow(tiles),
      if (series case final piles?) ...[gap(44), WideRow(piles, bleeds: true)],
      if (films case final row?) WideRow(row, bleeds: true),
      if (names.isNotEmpty) ...[gap(44), SideBySide(names, gap: 24)],
      gap(44),
      WideRow(
        Builder(
          builder: (context) =>
              books(across(MediaQuery.sizeOf(context).width - UiEdge.page * 2)),
        ),
      ),
    ],
  );
}
