import 'package:material_ui/material_ui.dart';

import '../press.dart';
import '../tokens.dart';
import '../tones.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'standing.dart';

class CouchTile extends StatelessWidget {
  const CouchTile(
    this.title,
    this.run, {
    this.detail,
    this.icon,
    this.trailing,
    this.on,
    this.first = false,
    super.key,
  });
  final String title;
  final String? detail;
  final IconData? icon;
  final Widget? trailing;
  final bool? on;
  final bool first;
  final VoidCallback? run;

  static const least = 78.0;

  @override
  Widget build(BuildContext context) {
    final act = run;
    if (act == null) return _row(context, .5);
    return MergeSemantics(
      child: Semantics(
        toggled: on,
        child: Press(
          [title, ?detail].join(', '),
          act,
          Builder(builder: (context) => _row(context, 1)),
          first: first,
          radius: UiCorner.group,
          grow: false,
        ),
      ),
    );
  }

  Widget _row(BuildContext context, double strength) {
    final tone = Tones.of(context);
    return Opacity(
      opacity: strength,
      child: Container(
        constraints: const BoxConstraints(minHeight: least),
        padding: const EdgeInsets.symmetric(horizontal: 26, vertical: 14),
        child: Row(
          spacing: 22,
          children: [
            if (icon case final mark?) WpGlyph(mark, size: 31, color: tone.ink),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: [
                  text(title, 29, weight: FontWeight.w500, tracking: -.3),
                  if (detail case final line?)
                    text(line, 24, color: tone.secondary),
                ],
              ),
            ),
            ?trailing,
            if (on case final value?) CouchSwitch(value),
          ],
        ),
      ),
    );
  }
}

class CouchSwitch extends StatelessWidget {
  const CouchSwitch(this.on, {super.key});
  final bool on;

  static const _size = Size(76, 42), _pad = 5.0;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final time = MediaQuery.disableAnimationsOf(context)
        ? Duration.zero
        : CouchLook.change;
    final knob = _size.height - _pad * 2;
    return AnimatedContainer(
      duration: time,
      width: _size.width,
      height: _size.height,
      padding: const EdgeInsets.all(_pad),
      alignment: on
          ? AlignmentDirectional.centerEnd
          : AlignmentDirectional.centerStart,
      decoration: BoxDecoration(
        color: on ? _green(tone) : tone.ink.withValues(alpha: .3),
        borderRadius: BorderRadius.circular(_size.height),
      ),
      child: DecoratedBox(
        decoration: const BoxDecoration(
          color: Colors.white,
          shape: BoxShape.circle,
        ),
        child: SizedBox.square(dimension: knob),
      ),
    );
  }

  static Color _green(Tones tone) =>
      tone == Tones.focused ? const Color(0xff1f9d43) : const Color(0xff30d158);
}
