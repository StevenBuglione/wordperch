import 'dart:async';
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../ui/couch/glow.dart';
import '../../../ui/couch/standing.dart';
import '../../../ui/tones.dart';
import '../../library_session.dart';
import '../cover_faces.dart';
import '../seated_cover.dart';

class Standee extends StatelessWidget {
  const Standee(
    this.session,
    this.book,
    this.height, {
    required this.widest,
    super.key,
  });
  final LibrarySession session;
  final CoverRef book;
  final double height, widest;

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: CoverFaces.of(session).watch(book),
    builder: (context, _, child) => child!,
    child: Stack(
      clipBehavior: Clip.none,
      children: [
        const Positioned(
          left: -400,
          right: -400,
          top: -230,
          bottom: -190,
          child: CouchHalo(),
        ),
        const Positioned(
          left: 0,
          right: 0,
          bottom: -4,
          height: 12,
          child: DecoratedBox(
            decoration: BoxDecoration(
              boxShadow: [BoxShadow(color: Color(0xcc000000), blurRadius: 18)],
            ),
          ),
        ),
        Positioned(
          left: 0,
          right: 0,
          bottom: -Mirror.fall - 5,
          height: Mirror.fall,
          child: Mirror(session, book),
        ),
        Lifted(
          by: 1.025,
          tilt: .5,
          child: DecoratedBox(
            decoration: const BoxDecoration(
              boxShadow: [
                BoxShadow(
                  color: Color(0x80000000),
                  blurRadius: 80,
                  spreadRadius: -6,
                  offset: Offset(0, 24),
                ),
              ],
            ),
            child: Stack(
              children: [
                Standing(
                  false,
                  child: SeatedCover(session, book, height, widest: widest),
                ),
                const Positioned.fill(child: _Spine()),
              ],
            ),
          ),
        ),
      ],
    ),
  );
}

class _Spine extends StatelessWidget {
  const _Spine();

  @override
  Widget build(BuildContext context) => const IgnorePointer(
    child: DecoratedBox(
      decoration: BoxDecoration(
        borderRadius: BorderRadius.all(Radius.circular(10)),
        gradient: LinearGradient(
          colors: [
            Color(0x33ffffff),
            Color(0x00ffffff),
            Color(0x2e000000),
            Color(0x14ffffff),
            Color(0x00ffffff),
          ],
          stops: [0, .016, .034, .052, .12],
        ),
      ),
    ),
  );
}

class Mirror extends StatefulWidget {
  const Mirror(this.session, this.book, {super.key});
  final LibrarySession session;
  final CoverRef book;

  static const fall = 92.0;

  @override
  State<Mirror> createState() => _MirrorState();
}

class _MirrorState extends State<Mirror> {
  ui.Image? _image;
  int _ask = 0;

  @override
  void initState() {
    super.initState();
    unawaited(_load());
  }

  @override
  void didUpdateWidget(Mirror old) {
    super.didUpdateWidget(old);
    if (old.book.id != widget.book.id) unawaited(_load());
  }

  Future<void> _load() async {
    final ask = ++_ask;
    final cover = widget.book.drawn
        ? null
        : await widget.session.cover(widget.book.id);
    if (!mounted || ask != _ask) return;
    if (cover == null) return _show(null);
    final stream = ResizeImage(
      cover,
      width: 240,
      policy: ResizeImagePolicy.fit,
    ).resolve(ImageConfiguration.empty);
    late final ImageStreamListener listener;
    listener = ImageStreamListener((info, _) {
      stream.removeListener(listener);
      if (mounted && ask == _ask) _show(info.image.clone());
      info.dispose();
    }, onError: (_, _) => stream.removeListener(listener));
    stream.addListener(listener);
  }

  void _show(ui.Image? image) => setState(() {
    _image?.dispose();
    _image = image;
  });

  @override
  void dispose() {
    _image?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) =>
      CustomPaint(painter: _image == null ? null : _MirrorPainter(_image!));
}

class _MirrorPainter extends CustomPainter {
  const _MirrorPainter(this.image);
  final ui.Image image;

  static const _step = 4.0;

  @override
  void paint(Canvas canvas, Size size) {
    final wide = image.width.toDouble(), tall = image.height.toDouble();
    final scale = wide / size.width;
    canvas
      ..save()
      ..scale(1, -1);
    for (var y = 0.0; y < size.height; y += _step) {
      final left = 1 - y / size.height;
      canvas.drawImageRect(
        image,
        Rect.fromLTWH(0, tall - (y + _step) * scale, wide, _step * scale),
        Rect.fromLTWH(0, -y - _step, size.width, _step),
        Paint()
          ..filterQuality = FilterQuality.low
          ..color = Color.fromRGBO(0, 0, 0, .36 * left * left),
      );
    }
    canvas.restore();
  }

  @override
  bool shouldRepaint(_MirrorPainter old) => old.image != image;
}

class CouchHalo extends StatelessWidget {
  const CouchHalo({super.key});

  @override
  Widget build(BuildContext context) {
    final glow = CouchStage.of(context)?.glow;
    if (glow == null || !Tones.of(context).isDark) return const SizedBox();
    return CustomPaint(painter: _HaloPainter(glow));
  }
}

class _HaloPainter extends CustomPainter {
  _HaloPainter(this.glow) : super(repaint: glow);
  final CouchGlow glow;

  @override
  void paint(Canvas canvas, Size size) {
    final color = glow.warmth;
    if (color == null) return;
    canvas
      ..save()
      ..translate(size.width / 2, size.height / 2)
      ..scale(size.width / 2, size.height / 2)
      ..drawRect(
        const Rect.fromLTRB(-1, -1, 1, 1),
        Paint()
          ..blendMode = BlendMode.screen
          ..shader = ui.Gradient.radial(
            Offset.zero,
            1,
            [
              for (final share in const [1.0, .82, .5, .2, .05, 0.0])
                color.withValues(alpha: .4 * share * glow.amount),
            ],
            const [0, .22, .45, .7, .87, 1],
          ),
      )
      ..restore();
  }

  @override
  bool shouldRepaint(_HaloPainter old) => old.glow != glow;
}
