import 'package:flutter/material.dart';
import '../kit.dart';

typedef PassageAction = (String, IconData, VoidCallback);

/// Web selections do not reliably open Flutter's native edit toolbar.
/// The footer has the same height as the page arrows, so showing it
/// never changes the range the reader just selected.
class PassageTools extends StatelessWidget {
  const PassageTools(this.actions, this.ink, this.dismiss, {super.key});
  final List<PassageAction> actions;
  final Color ink;
  final VoidCallback dismiss;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (c, box) {
      final controls = [...actions, ('Close selection', Icons.close, () {})];
      final width = controls.length * 44.0;
      final row = Row(
        mainAxisSize: MainAxisSize.min,
        mainAxisAlignment: MainAxisAlignment.spaceEvenly,
        children: [
          for (final (title, icon, run) in controls)
            Tooltip(
              message: title,
              excludeFromSemantics: true,
              child: circle(
                title,
                icon,
                () {
                  dismiss();
                  run();
                },
                flat: true,
                tint: ink,
              ),
            ),
        ],
      );
      return SizedBox(
        height: 44,
        child: box.maxWidth >= width
            ? row
            : SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                child: row,
              ),
      );
    },
  );
}
