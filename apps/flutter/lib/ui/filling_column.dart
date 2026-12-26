import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

class FillingColumn extends StatelessWidget {
  const FillingColumn({
    required this.children,
    this.maxWidth = double.infinity,
    this.padding = EdgeInsets.zero,
    super.key,
  });
  final List<Widget> children;
  final double maxWidth;
  final EdgeInsets padding;

  @override
  Widget build(BuildContext context) => SliverLayoutBuilder(
    builder: (context, room) => SliverPadding(
      padding: EdgeInsets.symmetric(
        horizontal: math.max(0, (room.crossAxisExtent - maxWidth) / 2),
      ),
      sliver: SliverFillRemaining(
        hasScrollBody: false,
        child: Padding(
          padding: padding,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: children,
          ),
        ),
      ),
    ),
  );
}
