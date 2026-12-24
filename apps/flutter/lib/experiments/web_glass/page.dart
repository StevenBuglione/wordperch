import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

import '../../ui/glass_capture.dart';
import '../../ui/glass_look.dart';
import '../../ui/glass_pane.dart';
import 'parts.dart';
import 'rings.dart';

enum GlassRoute { none, app, capture, rings, parts }

Future<List<ui.Image>> paintCovers(int count) async {
  final covers = <ui.Image>[];
  for (var i = 0; i < count; i++) {
    final random = math.Random(i + 7);
    final hue = (i * 47) % 360;
    Color shade(double turn, double full, double light) =>
        HSLColor.fromAHSL(1, (hue + turn) % 360, full, light).toColor();
    const box = Rect.fromLTWH(0, 0, 360, 540);
    final recorder = ui.PictureRecorder();
    final canvas = Canvas(recorder, box)
      ..drawRect(
        box,
        Paint()
          ..shader = ui.Gradient.linear(Offset.zero, box.bottomRight, [
            shade(0, .7, .55),
            shade(40, .6, .25),
          ]),
      );
    for (var line = 0; line < 9; line++) {
      canvas.drawCircle(
        Offset(random.nextDouble() * 360, random.nextDouble() * 540),
        20 + random.nextDouble() * 90,
        Paint()..color = shade(random.nextDouble() * 180, .8, .6),
      );
    }
    for (var line = 0; line < 14; line++) {
      canvas.drawRect(
        Rect.fromLTWH(24, 30 + line * 36, 312 - random.nextDouble() * 160, 9),
        Paint()..color = const Color(0xffffffff),
      );
    }
    final picture = recorder.endRecording();
    final drawn = await picture.toImage(360, 540);
    final pixels = await drawn.toByteData();
    picture.dispose();
    drawn.dispose();
    covers.add(await _decode(pixels!));
  }
  return covers;
}

Future<ui.Image> _decode(ByteData pixels) async {
  final buffer = await ui.ImmutableBuffer.fromUint8List(
    pixels.buffer.asUint8List(),
  );
  final codec = await ui.ImageDescriptor.raw(
    buffer,
    width: 360,
    height: 540,
    pixelFormat: ui.PixelFormat.rgba8888,
  ).instantiateCodec();
  return (await codec.getNextFrame()).image;
}

class WebGlassPage extends StatefulWidget {
  const WebGlassPage({
    required this.covers,
    required this.route,
    this.parts = '',
    this.pale = false,
    this.menu = false,
    this.start = 300,
    this.speed = 0,
    this.nudges = 0,
    this.network = false,
    this.pulse = false,
    super.key,
  });

  final List<ui.Image> covers;
  final GlassRoute route;
  final String parts;
  final bool pale, menu;
  final double start, speed;
  final int nudges;
  final bool network, pulse;

  @override
  State<WebGlassPage> createState() => _WebGlassPageState();
}

class _WebGlassPageState extends State<WebGlassPage>
    with SingleTickerProviderStateMixin {
  late final scroll = ScrollController(initialScrollOffset: widget.start);
  late final Ticker ticker = createTicker(_move);
  int _nudged = 0;
  final _beat = ValueNotifier(0);

  @override
  void initState() {
    super.initState();
    if (widget.speed > 0 || widget.nudges > 0 || widget.pulse) ticker.start();
  }

  void _move(Duration time) {
    if (widget.pulse) {
      _beat.value = time.inMilliseconds;
      return;
    }
    if (!scroll.hasClients) return;
    if (widget.speed <= 0) {
      if (++_nudged >= widget.nudges) ticker.stop();
      scroll.jumpTo(widget.start + (ticker.isActive ? _nudged % 2 : 0));
      return;
    }
    final far = scroll.position.maxScrollExtent;
    final gone = time.inMicroseconds / 1e6 * widget.speed;
    final lap = gone % (2 * far);
    scroll.jumpTo(lap > far ? 2 * far - lap : lap);
  }

  @override
  void dispose() {
    ticker.dispose();
    _beat.dispose();
    scroll.dispose();
    super.dispose();
  }

  Widget _glass(List<GlassShape> Function(Size size) shapes) {
    final look = widget.pale ? GlassLook.day : GlassLook.night;
    const child = SizedBox.expand();
    return Positioned.fill(
      child: IgnorePointer(
        child: switch (widget.route) {
          GlassRoute.none => child,
          GlassRoute.app => GlassPane(
            shapes: shapes,
            look: look,
            apart: true,
            child: child,
          ),
          GlassRoute.capture => CapturedGlassPane(
            shapes: shapes,
            look: look,
            child: child,
          ),
          GlassRoute.parts => FallbackParts(
            shapes: shapes,
            look: look,
            parts: widget.parts,
          ),
          GlassRoute.rings => RingGlassPane(
            shapes: shapes,
            look: look,
            child: child,
          ),
        },
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final ink = widget.pale ? const Color(0xff111111) : const Color(0xfff4f4f4);
    return ColoredBox(
      color: widget.pale ? const Color(0xfffffefb) : const Color(0xff101012),
      child: LayoutBuilder(
        builder: (context, box) {
          final across = box.maxWidth > 700 ? 6 : 2;
          final wide = (box.maxWidth - 32 - (across - 1) * 14) / across;
          return Stack(
            children: [
              Positioned.fill(
                child: RepaintBoundary(
                  child: ListView.builder(
                    controller: scroll,
                    itemExtent: wide * 1.5 + 58,
                    itemCount: 60,
                    itemBuilder: (context, row) => Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 16),
                      child: Row(
                        children: [
                          for (var i = 0; i < across; i++) ...[
                            if (i > 0) const SizedBox(width: 14),
                            Expanded(child: _book(row * across + i, wide, ink)),
                          ],
                        ],
                      ),
                    ),
                  ),
                ),
              ),
              _glass(
                (size) => [
                  GlassShape(const Rect.fromLTWH(16, 59, 44, 44), 22),
                  GlassShape(Rect.fromLTWH(size.width - 60, 59, 44, 44), 22),
                ],
              ),
              if (widget.menu)
                _glass(
                  (size) => [
                    GlassShape(
                      Rect.fromLTWH(size.width - 266, 112, 250, 264),
                      28,
                    ),
                  ],
                ),
              _glass(
                (size) => [
                  GlassShape(
                    Rect.fromLTWH(16, size.height - 149, size.width - 32, 54),
                    27,
                  ),
                ],
              ),
              _glass(
                (size) => [
                  GlassShape(
                    Rect.fromLTWH(16, size.height - 85, size.width - 104, 62),
                    31,
                  ),
                  GlassShape(
                    Rect.fromLTWH(size.width - 78, size.height - 85, 62, 62),
                    31,
                  ),
                ],
              ),
              if (widget.pulse)
                Positioned(
                  left: 180,
                  top: 400,
                  width: 40,
                  height: 40,
                  child: RepaintBoundary(
                    child: CustomPaint(painter: _Pulse(_beat)),
                  ),
                ),
            ],
          );
        },
      ),
    );
  }

  Widget _book(int index, double wide, Color ink) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      ClipRRect(
        borderRadius: BorderRadius.circular(8),
        child: widget.network
            ? Image.network(
                Uri.base.resolve('/cover/${index % 24}.jpg').toString(),
                width: wide,
                height: wide * 1.5,
                fit: BoxFit.cover,
              )
            : RawImage(
                image: widget.covers[index % widget.covers.length],
                width: wide,
                height: wide * 1.5,
                fit: BoxFit.cover,
                filterQuality: FilterQuality.medium,
              ),
      ),
      const SizedBox(height: 8),
      Text(
        'Synthetic book $index',
        maxLines: 1,
        style: TextStyle(
          color: ink,
          fontFamily: 'Inter',
          fontSize: 15,
          fontWeight: FontWeight.w600,
        ),
      ),
      Text(
        'A made up author',
        style: TextStyle(
          color: ink.withValues(alpha: .6),
          fontFamily: 'Inter',
          fontSize: 13,
        ),
      ),
    ],
  );
}

class _Pulse extends CustomPainter {
  _Pulse(this.beat) : super(repaint: beat);
  final ValueNotifier<int> beat;

  @override
  void paint(Canvas canvas, Size size) => canvas.drawRect(
    Offset.zero & size,
    Paint()..color = Color.fromRGBO(255, beat.value % 256, 0, 1),
  );

  @override
  bool shouldRepaint(_Pulse old) => old.beat != beat;
}
