import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/settings/phone_rows.dart' show CountBadge;
import '../../reader/settings/route.dart';

abstract final class ListMeasure {
  static const row = 52.0, tile = 28.0, tileCorner = 7.0;
  static const start = 18.0, beside = 15.0, end = 22.0, lineEnd = 20.0;
  static const between = 35.0, corner = 26.0;
  static const text = start + tile + beside;
}

class SettingsGroup extends StatelessWidget {
  const SettingsGroup(
    this.lines, {
    this.title,
    this.footer,
    this.indent = ListMeasure.text,
    super.key,
  });
  final List<Widget> lines;
  final String? title, footer;
  final double indent;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    Widget aside(
      String words,
      EdgeInsets room,
      double size, {
      bool head = false,
    }) => Padding(
      padding: room,
      child: Semantics(
        header: head,
        child: Text(
          words,
          style: type(
            size,
            height: 1.3,
            tracking: -.1,
            weight: head ? FontWeight.w500 : FontWeight.w400,
            color: tones.secondary,
          ),
        ),
      ),
    );
    return Padding(
      padding: const EdgeInsets.only(bottom: ListMeasure.between),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (title case final words?)
            aside(
              words,
              const EdgeInsets.fromLTRB(20, 0, 20, 8),
              15,
              head: true,
            ),
          SettingsCard(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                for (final (i, line) in lines.indexed) ...[
                  if (i > 0)
                    Padding(
                      padding: EdgeInsets.only(
                        left: indent,
                        right: ListMeasure.lineEnd,
                      ),
                      child: SizedBox(
                        height: 1,
                        child: ColoredBox(
                          color: tones.ink.withValues(alpha: .125),
                        ),
                      ),
                    ),
                  line,
                ],
              ],
            ),
          ),
          if (footer case final words?)
            aside(words, const EdgeInsets.fromLTRB(20, 8, 20, 0), 13),
        ],
      ),
    );
  }
}

class SettingsCard extends StatelessWidget {
  const SettingsCard({required this.child, super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) => Material(
    color: preferenceSurface(context),
    shape: const RoundedSuperellipseBorder(
      borderRadius: BorderRadius.all(Radius.circular(ListMeasure.corner)),
    ),
    clipBehavior: Clip.antiAlias,
    child: child,
  );
}

class SettingsLine extends StatelessWidget {
  const SettingsLine(
    this.title, {
    this.value,
    this.detail,
    this.leading,
    this.trailing,
    this.badge = 0,
    this.action = false,
    this.open,
    super.key,
  });
  final String title;
  final String? value, detail;
  final Widget? leading, trailing;
  final int badge;
  final bool action;
  final VoidCallback? open;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return Semantics(
      container: true,
      button: open != null,
      child: InkWell(
        onTap: open,
        splashFactory: NoSplash.splashFactory,
        highlightColor: tones.ink.withValues(alpha: .1),
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: ListMeasure.row),
          child: Padding(
            padding: const EdgeInsets.only(
              left: ListMeasure.start,
              right: ListMeasure.end,
            ),
            child: Row(
              children: [
                if (leading case final mark?) ...[
                  mark,
                  const SizedBox(width: ListMeasure.beside),
                ] else
                  const SizedBox(width: 2),
                Expanded(child: _words(tones)),
                if (badge > 0)
                  Padding(
                    padding: const EdgeInsets.only(left: 8),
                    child: CountBadge(badge),
                  ),
                if (trailing case final last?) ...[
                  const SizedBox(width: 10),
                  last,
                ] else if (open != null && !action) ...[
                  const SizedBox(width: 11),
                  const ListArrow(),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _words(Tones tones) {
    Text words(String text, double size, Color color) => Text(
      text,
      style: type(size, tracking: size > 16 ? -.3 : -.15, color: color),
    );
    final name = words(title, 17, action ? tones.accent : tones.ink);
    return Padding(
      padding: EdgeInsets.symmetric(
        vertical: leading == null && value == null ? 11 : 7,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (value case final fact?)
            SizedBox(
              width: double.infinity,
              child: Wrap(
                alignment: WrapAlignment.spaceBetween,
                spacing: 10,
                children: [name, words(fact, 17, tones.secondary)],
              ),
            )
          else
            name,
          if (detail case final more?)
            Padding(
              padding: const EdgeInsets.only(top: 1),
              child: words(more, 15, tones.secondary),
            ),
        ],
      ),
    );
  }
}

class ListArrow extends StatelessWidget {
  const ListArrow({super.key});

  @override
  Widget build(BuildContext context) => CustomPaint(
    size: const Size(7, 12.6),
    painter: _Arrow(Tones.of(context).ink.withValues(alpha: .28)),
  );
}

class _Arrow extends CustomPainter {
  const _Arrow(this.color);
  final Color color;

  @override
  void paint(Canvas canvas, Size size) => canvas.drawPath(
    Path()
      ..moveTo(1.1, 1.1)
      ..lineTo(size.width - 1.1, size.height / 2)
      ..lineTo(1.1, size.height - 1.1),
    Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 2.1
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round
      ..color = color,
  );

  @override
  bool shouldRepaint(_Arrow old) => old.color != color;
}
