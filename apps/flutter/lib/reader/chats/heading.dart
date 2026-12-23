import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';

class ChatHeading extends StatelessWidget {
  const ChatHeading(this.label, {this.open, super.key});
  final String label;
  final VoidCallback? open;

  @override
  Widget build(BuildContext context) {
    final heading = Semantics(
      header: true,
      child: text(label, 25, bold: true, tracking: -.6),
    );
    final go = open;
    if (go == null) return heading;
    return Align(
      alignment: AlignmentDirectional.centerStart,
      child: Press(
        label,
        go,
        ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 44),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            spacing: 4,
            children: [
              Flexible(child: heading),
              WpGlyph(
                Icons.chevron_right,
                size: 19,
                color: Tones.of(context).secondary,
              ),
            ],
          ),
        ),
        radius: 10,
        grow: false,
      ),
    );
  }
}
