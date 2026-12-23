import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../ui/phone_clock.dart';
import '../../ui/typography.dart';

class PreviewStatus extends StatelessWidget {
  const PreviewStatus(this.ink, {super.key});
  final ValueListenable<Brightness> ink;

  @override
  Widget build(BuildContext context) => Positioned(
    top: 0,
    left: 0,
    right: 0,
    height: 59,
    child: ValueListenableBuilder(
      valueListenable: PhoneClock.hidden,
      builder: (context, hidden, child) => IgnorePointer(
        ignoring: hidden,
        child: AnimatedOpacity(
          opacity: hidden ? 0 : 1,
          duration: const Duration(milliseconds: 200),
          child: child,
        ),
      ),
      child: ExcludeSemantics(
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: () => ServicesBinding.instance.channelBuffers.push(
            SystemChannels.statusBar.name,
            SystemChannels.statusBar.codec.encodeMethodCall(
              const MethodCall('handleScrollToTop'),
            ),
            (_) {},
          ),
          child: ValueListenableBuilder(
            valueListenable: ink,
            builder: (context, ink, _) => TweenAnimationBuilder(
              tween: ColorTween(
                end: ink == Brightness.light ? Colors.white : Colors.black,
              ),
              duration: const Duration(milliseconds: 180),
              builder: (context, color, _) => _marks(color!),
            ),
          ),
        ),
      ),
    ),
  );

  Widget _marks(Color color) => Stack(
    children: [
      Align(
        alignment: const Alignment(0, .1),
        child: Container(
          width: 122,
          height: 35,
          decoration: BoxDecoration(
            color: Colors.black,
            borderRadius: BorderRadius.circular(20),
          ),
        ),
      ),
      Positioned(
        left: 50,
        top: 21,
        child: Text(
          '9:41',
          textScaler: TextScaler.noScaling,
          style: type(17, weight: FontWeight.w600, color: color),
        ),
      ),
      Positioned(
        right: 31,
        top: 25,
        child: CustomPaint(size: const Size(78, 13), painter: _Signs(color)),
      ),
    ],
  );
}

class _Signs extends CustomPainter {
  const _Signs(this.color);
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final fill = Paint()..color = color;
    for (var i = 0; i < 4; i++) {
      final height = 4.0 + i * 2.7;
      canvas.drawRRect(
        RRect.fromLTRBR(
          i * 5.0,
          12.2 - height,
          i * 5.0 + 3.2,
          12.2,
          const Radius.circular(1),
        ),
        fill,
      );
    }
    final wave = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = 2.3;
    for (final radius in [10.5, 6.6]) {
      canvas.drawArc(
        Rect.fromCircle(center: const Offset(34, 11.5), radius: radius),
        -2.33,
        1.52,
        false,
        wave,
      );
    }
    canvas
      ..drawCircle(const Offset(34, 10.6), 1.8, fill)
      ..drawRRect(
        RRect.fromLTRBR(51, .5, 74.5, 12.5, const Radius.circular(3.8)),
        Paint()
          ..color = color.withValues(alpha: .4)
          ..style = PaintingStyle.stroke,
      )
      ..drawRRect(
        RRect.fromLTRBR(53, 2.5, 72.5, 10.5, const Radius.circular(2.2)),
        fill,
      )
      ..drawRRect(
        RRect.fromLTRBR(76, 4.5, 77.4, 8.5, const Radius.circular(1)),
        Paint()..color = color.withValues(alpha: .5),
      );
  }

  @override
  bool shouldRepaint(_Signs old) => old.color != color;
}
