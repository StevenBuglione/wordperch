import 'package:material_ui/material_ui.dart';

import 'actions.dart';
import 'adaptive.dart';
import 'glass_surface.dart';
import 'motion.dart';
import 'reader_sheet.dart';
import 'sheet_pull.dart';
import 'tokens.dart';
import 'tones.dart';
import 'typography.dart';

bool floatingTray(BuildContext context) {
  final d = displayOf(context);
  return d.mobile && !d.short;
}

bool roomyTray(BuildContext context) =>
    floatingTray(context) && MediaQuery.sizeOf(context).width >= 380;

Future<void> showReadingTray(
  BuildContext context,
  Widget content, {
  Widget Function(Widget tray)? dress,
}) {
  final phone = floatingTray(context);
  return showReaderSheet<void>(
    context: context,
    backgroundColor: Colors.transparent,
    barrierColor: phone ? const Color(0x52000000) : const Color(0x44000000),
    sheetAnimationStyle: AnimationStyle(
      duration: motion(context, phone ? 460 : 320),
      reverseDuration: motion(context, phone ? 310 : 245),
    ),
    constraints: BoxConstraints(maxWidth: displayOf(context).short ? 760 : 540),
    builder: (context) {
      final floating = floatingTray(context);
      final tray = _Tray(
        floating
            ? SafeArea(
                top: false,
                minimum: EdgeInsets.only(bottom: roomyTray(context) ? 40 : 24),
                child: content,
              )
            : content,
      );
      final panel = dress?.call(tray) ?? tray;
      return floating
          ? Padding(
              padding: const EdgeInsets.fromLTRB(8, 4, 8, 8),
              child: panel,
            )
          : SafeArea(
              minimum: const EdgeInsets.fromLTRB(10, 4, 10, 10),
              child: panel,
            );
    },
  );
}

class _Tray extends StatelessWidget {
  const _Tray(this.child);
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final raised = Tones.of(context).raised;
    final radius = floatingTray(context) ? UiCorner.floating : UiCorner.sheet;
    if (displayOf(context).mobile) {
      return Material(
        color: raised,
        clipBehavior: Clip.antiAlias,
        shape: RoundedSuperellipseBorder(
          borderRadius: BorderRadius.circular(radius),
        ),
        child: child,
      );
    }
    return GlassSurface(
      radius: radius,
      child: Material(color: raised.withValues(alpha: .34), child: child),
    );
  }
}

class ReadingTray extends StatelessWidget {
  const ReadingTray({
    required this.title,
    required this.closeLabel,
    required this.child,
    this.backLabel,
    this.back,
    super.key,
  });

  final String title, closeLabel;
  final String? backLabel;
  final VoidCallback? back;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final duration = motion(context, 255);
    final nested = back != null;
    final floating = floatingTray(context) && !nested;
    final trailing = displayOf(context).mobile;
    final close = circle(
      closeLabel,
      floating ? Icons.close_rounded : Icons.close,
      () => Navigator.pop(context),
    );
    return PopScope<void>(
      canPop: !nested,
      onPopInvokedWithResult: (popped, _) {
        if (popped) return;
        SheetPull.away(context) ? Navigator.pop(context) : back?.call();
      },
      child: readingResize(
        duration,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (!floating)
              Container(
                width: 34,
                height: 4,
                margin: const EdgeInsets.only(top: 8),
                decoration: BoxDecoration(
                  borderRadius: BorderRadius.circular(2),
                  color: Tones.of(context).ink.withValues(alpha: .28),
                ),
              ),
            Padding(
              padding: floating
                  ? const EdgeInsets.fromLTRB(16, 14, 16, 12)
                  : const EdgeInsets.fromLTRB(10, 3, 10, 8),
              child: Row(
                children: [
                  if (nested)
                    circle(backLabel!, Icons.chevron_left, back!)
                  else if (!trailing)
                    close,
                  SizedBox(width: trailing && !nested ? 6 : 10),
                  Expanded(
                    child: Semantics(
                      header: true,
                      child: text(title, 20, bold: true, tracking: -.45),
                    ),
                  ),
                  if (nested)
                    circle(
                      closeLabel,
                      Icons.check,
                      () => Navigator.pop(context),
                    )
                  else if (trailing)
                    close,
                ],
              ),
            ),
            Flexible(
              child: SingleChildScrollView(
                key: ValueKey(nested),
                padding: floating
                    ? EdgeInsets.symmetric(
                        horizontal: roomyTray(context) ? 28 : 20,
                      )
                    : const EdgeInsets.fromLTRB(18, 0, 18, 18),
                child: floating
                    ? child
                    : TweenAnimationBuilder<double>(
                        duration: motion(context, 200),
                        curve: curve,
                        tween: Tween(begin: 0, end: 1),
                        builder: (_, value, body) =>
                            Opacity(opacity: value, child: body),
                        child: child,
                      ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

Widget readingResize(Duration duration, {required Widget child}) =>
    duration == Duration.zero
    ? child
    : AnimatedSize(
        alignment: Alignment.topCenter,
        duration: duration,
        curve: curve,
        child: child,
      );

class ReadingThumb extends SliderComponentShape {
  const ReadingThumb({required this.animate, this.fill});
  final bool animate;
  final Color? fill;

  @override
  Size getPreferredSize(bool isEnabled, bool isDiscrete) => const Size(36, 22);

  @override
  void paint(
    PaintingContext context,
    Offset center, {
    required Animation<double> activationAnimation,
    required Animation<double> enableAnimation,
    required bool isDiscrete,
    required TextPainter labelPainter,
    required RenderBox parentBox,
    required SliderThemeData sliderTheme,
    required TextDirection textDirection,
    required double value,
    required double textScaleFactor,
    required Size sizeWithOverflow,
  }) {
    final contact = animate ? activationAnimation.value : 0.0;
    final bounds = Rect.fromCenter(
      center: center,
      width: 36 + 6 * contact,
      height: 22 + 6 * contact,
    );
    final thumb = RRect.fromRectAndRadius(bounds, const Radius.circular(18));
    context.canvas.drawShadow(
      Path()..addRRect(thumb),
      const Color(0x66000000),
      3,
      false,
    );
    context.canvas.drawRRect(
      thumb,
      Paint()..color = fill ?? sliderTheme.thumbColor!,
    );
    if (fill != null) {
      context.canvas.drawRRect(
        thumb.deflate(.25),
        Paint()
          ..color = const Color(0x29000000)
          ..style = PaintingStyle.stroke
          ..strokeWidth = .5,
      );
    }
  }
}
