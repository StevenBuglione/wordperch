import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';

class ChatSource extends StatelessWidget {
  const ChatSource(this.title, this.open, {super.key});
  final String title;
  final VoidCallback? open;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final color = tone.secondary;
    double grown(double size) =>
        MediaQuery.textScalerOf(context).scale(size).clamp(size, size * 1.6);
    final line = ConstrainedBox(
      constraints: BoxConstraints(minHeight: open == null ? 32 : 44),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          WpGlyph(Icons.chat_bubble_outline, size: grown(18), color: color),
          gap(7),
          Flexible(
            child: text(
              title,
              16,
              color: open == null ? color : tone.ink,
              lines: 2,
              phone: PhoneText.body,
            ),
          ),
          if (open != null) ...[
            gap(2),
            WpGlyph(Icons.chevron_right, size: grown(14), color: color),
          ],
        ],
      ),
    );
    final go = open;
    return go == null ? line : Press(title, go, line, grow: false, radius: 8);
  }
}
