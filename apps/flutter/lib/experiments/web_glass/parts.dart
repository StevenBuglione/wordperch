import 'dart:ui' as ui;

import 'package:flutter/widgets.dart';

import '../../domain/glass_tone.dart';
import '../../ui/glass_look.dart';
import '../../ui/glass_pane.dart';
import '../../ui/tones.dart';

class FallbackParts extends StatelessWidget {
  const FallbackParts({
    required this.shapes,
    required this.look,
    required this.parts,
    super.key,
  });

  final List<GlassShape> Function(Size size) shapes;
  final GlassLook look;
  final String parts;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) => Stack(
      children: [
        for (final shape in shapes(box.biggest)) ...[
          Positioned.fill(
            child: CustomPaint(painter: _Shadow(shape, parts, look)),
          ),
          if (_clip(shape) case final clipped?)
            Positioned.fromRect(rect: shape.box, child: clipped),
          Positioned.fill(child: CustomPaint(painter: _Rim(shape, parts))),
        ],
      ],
    ),
  );

  Widget? _clip(GlassShape shape) {
    final frost = BackdropFilter(
      filter: look.frost(),
      child: const SizedBox.expand(),
    );
    final round = BorderRadius.circular(shape.radius);
    if (parts.contains('p')) {
      return ClipPath(clipper: _Outline(shape.radius), child: frost);
    }
    if (parts.contains('q')) {
      return ClipRSuperellipse(borderRadius: round, child: frost);
    }
    if (parts.contains('r')) {
      return ClipRRect(borderRadius: round, child: frost);
    }
    return null;
  }
}

class _Outline extends CustomClipper<Path> {
  const _Outline(this.corner);

  final double corner;

  @override
  Path getClip(Size size) => Path()
    ..addRSuperellipse(
      RSuperellipse.fromRectAndRadius(
        Offset.zero & size,
        Radius.circular(corner),
      ),
    );

  @override
  bool shouldReclip(_Outline old) => old.corner != corner;
}

class _Shadow extends CustomPainter {
  _Shadow(this.shape, this.parts, this.look);

  final GlassShape shape;
  final String parts;
  final GlassLook look;
  static final _kept = <(Size, double), ui.Image>{};
  static const _reach = 60.0;
  static const _ratio = 3.0;

  void _draw(Canvas canvas, Rect box) {
    final edge = RSuperellipse.fromRectAndRadius(
      box,
      Radius.circular(shape.radius),
    );
    canvas
      ..save()
      ..clipPath(
        Path()
          ..fillType = PathFillType.evenOdd
          ..addRect(box.inflate(_reach))
          ..addRSuperellipse(edge),
      )
      ..drawRSuperellipse(edge.shift(const Offset(0, 8)), _soft)
      ..restore();
  }

  static final _soft = Paint()
    ..color = const Color(0x40000000)
    ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 13);

  @override
  void paint(Canvas canvas, Size size) {
    final box = shape.box;
    if (parts.contains('s')) _draw(canvas, box);
    if (parts.contains('u')) {
      canvas.drawRSuperellipse(
        RSuperellipse.fromRectAndRadius(
          box.shift(const Offset(0, 8)),
          Radius.circular(shape.radius),
        ),
        _soft,
      );
    }
    if (parts.contains('n')) {
      canvas.drawRRect(
        RRect.fromRectAndRadius(
          box.shift(const Offset(0, 8)),
          Radius.circular(shape.radius),
        ),
        _soft,
      );
    }
    if (parts.contains('i')) {
      final around = box.inflate(_reach);
      final image = _kept[(box.size, shape.radius)] ??= _keep(box.size);
      canvas.drawImageRect(
        image,
        Offset.zero & Size(image.width * 1.0, image.height * 1.0),
        around,
        Paint()..filterQuality = FilterQuality.low,
      );
    }
    final outline = shape.outline(Offset.zero);
    if (parts.contains('t')) {
      final tone =
          (GlassTone.largeness(box.shortestSide) > .5 ? look.large : look.small)
              .plainOn(look.ground);
      final cover = (1 - tone.gain).clamp(.02, 1.0);
      final grey = (tone.body / cover).clamp(0.0, 1.0);
      canvas.drawRSuperellipse(
        outline,
        Paint()
          ..color = Color.from(
            alpha: cover,
            red: grey,
            green: grey,
            blue: grey,
          ),
      );
    }
    if (parts.contains('d')) {
      final tones = look.pale ? Tones.paper : Tones.phoneDark;
      canvas.drawRSuperellipse(
        outline,
        Paint()..color = tones.raised.withValues(alpha: .86),
      );
    }
  }

  ui.Image _keep(Size size) {
    final recorder = ui.PictureRecorder();
    final canvas = Canvas(recorder)..scale(_ratio);
    _draw(canvas, const Offset(_reach, _reach) & size);
    final picture = recorder.endRecording();
    final image = picture.toImageSync(
      ((size.width + 2 * _reach) * _ratio).ceil(),
      ((size.height + 2 * _reach) * _ratio).ceil(),
    );
    picture.dispose();
    return image;
  }

  @override
  bool shouldRepaint(_Shadow old) => false;
}

class _Rim extends CustomPainter {
  const _Rim(this.shape, this.parts);

  final GlassShape shape;
  final String parts;

  @override
  void paint(Canvas canvas, Size size) {
    final line = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1
      ..color = const Color(0x55ffffff);
    final box = shape.box.deflate(.5);
    final corner = Radius.circular(shape.radius - .5);
    if (parts.contains('e')) {
      canvas.drawRSuperellipse(
        RSuperellipse.fromRectAndRadius(box, corner),
        line,
      );
    }
    if (parts.contains('o')) {
      canvas.drawRRect(RRect.fromRectAndRadius(box, corner), line);
    }
  }

  @override
  bool shouldRepaint(_Rim old) => false;
}
