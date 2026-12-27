import 'package:material_ui/material_ui.dart';

import 'press.dart';
import 'tokens.dart';
import 'tones.dart';
import 'typography.dart';

class AnswerCard extends StatelessWidget {
  const AnswerCard({
    required this.label,
    required this.plain,
    required this.child,
    this.fill,
    this.open,
    this.hold,
    this.foot,
    this.clip = Clip.none,
    super.key,
  });
  final String label, plain;
  final Widget child;
  final Widget? foot;
  final Color? fill;
  final VoidCallback? open, hold;
  final Clip clip;

  static Color fillOf(BuildContext context) {
    final tone = Tones.of(context);
    return tone.ink.withValues(alpha: tone == Tones.paper ? .05 : .07);
  }

  static const around = 20.0;

  @override
  Widget build(BuildContext context) {
    final body = Container(
      width: double.infinity,
      clipBehavior: clip,
      decoration: ShapeDecoration(
        color: fill ?? fillOf(context),
        shape: const RoundedSuperellipseBorder(
          borderRadius: BorderRadius.all(Radius.circular(UiCorner.group)),
        ),
      ),
      padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 18),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (label.isNotEmpty)
            text(
              label,
              14,
              color: muted,
              weight: FontWeight.w500,
              tracking: -.05,
              lines: 2,
              phone: PhoneText.note,
            ),
          if (label.isNotEmpty) const SizedBox(height: 14),
          child,
          if (foot case final foot?) ...[const SizedBox(height: 14), foot],
        ],
      ),
    );
    final run = open;
    if (run == null) return Semantics(label: plain, child: body);
    return Press(
      plain,
      run,
      body,
      onLongPress: hold,
      grow: false,
      radius: UiCorner.group,
    );
  }
}
