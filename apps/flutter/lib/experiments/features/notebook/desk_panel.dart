import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';

enum DeskTool {
  editor('Voice editor'),
  links('Sources & links'),
  compare('Connections'),
  card('Make a card');

  const DeskTool(this.label);
  final String label;
}

class DeskPanel extends StatelessWidget {
  const DeskPanel(this.tool, this.close, this.child, {super.key});
  final DeskTool tool;
  final VoidCallback close;
  final Widget child;
  @override
  Widget build(BuildContext context) => Container(
    decoration: pane(fill: const Color(0xee201f20), line: glass, radius: 22),
    padding: const EdgeInsets.fromLTRB(18, 8, 12, 12),
    child: Column(
      children: [
        Row(
          children: [
            Expanded(child: text(tool.label, 19, bold: true, lines: 1)),
            circle('Close panel', Icons.close, close, flat: true, size: 42),
          ],
        ),
        Expanded(
          child: SingleChildScrollView(
            primary: false,
            padding: const EdgeInsets.only(top: 10, right: 6, bottom: 12),
            child: child,
          ),
        ),
      ],
    ),
  );
}
