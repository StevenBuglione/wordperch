import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../chat/phone_passage.dart';
import 'desk.dart';

class AnswerSources extends StatelessWidget {
  const AnswerSources(this.desk, this.cites, {super.key});
  final ChatDesk desk;
  final List<Json> cites;

  @override
  Widget build(BuildContext context) => Wrap(
    spacing: 14,
    children: [
      for (final cite in cites)
        if (cite['origin'] == 'chat')
          ChatSource(cite['label'] as String? ?? '', switch (cite['thread']) {
            final String thread => () => unawaited(desk.open(thread)),
            _ => null,
          })
        else
          PhoneAttribution(
            (cite['label'] as String).replaceAll(' · ', ', '),
            cite['quote'] as String?,
          ),
    ],
  );
}

class ChatSource extends StatelessWidget {
  const ChatSource(this.title, this.open, {super.key});
  final String title;
  final VoidCallback? open;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final color = open == null ? tone.secondary : tone.accent;
    double grown(double size) =>
        MediaQuery.textScalerOf(context).scale(size).clamp(size, size * 1.6);
    final line = ConstrainedBox(
      constraints: BoxConstraints(minHeight: open == null ? 32 : 44),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          WpGlyph(Icons.chat_bubble_outline, size: grown(16), color: color),
          gap(7),
          Flexible(
            child: text(
              title,
              14,
              color: color,
              weight: FontWeight.w500,
              lines: 2,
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
