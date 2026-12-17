import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import '../catalog/typeset_jacket.dart';

String coverAsset(int id, bool audio) {
  final name = audio
      ? 'audio-review'
      : id == 0
      ? 'river-gate'
      : id <= 6
      ? 'library-review'
      : 'more-jackets';
  return 'assets/$name.jpg';
}

/// A compositor repaint boundary alone still runs full-screen filters with
/// software CanvasKit. Rasterize only the small jacket at its logical size.
/// The caret, scrolling and selection can then repaint over one static bitmap.
class CoverLight extends StatefulWidget {
  const CoverLight(this.id, this.audio, this.size, this.dim, {super.key})
    : image = null;
  const CoverLight.fromImage(
    ImageProvider this.image,
    this.size,
    this.dim, {
    super.key,
  }) : id = 0,
       audio = false;
  final ImageProvider? image;
  final int id;
  final bool audio;
  final Size size;
  final double dim;

  @override
  State<CoverLight> createState() => _CoverLight();
}

class _CoverLight extends State<CoverLight> {
  late final _listener = ImageStreamListener(_received);
  ImageStream? _source;
  ui.Image? _image;
  int _generation = 0;
  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void didUpdateWidget(CoverLight old) {
    super.didUpdateWidget(old);
    if (old.image != widget.image ||
        old.id != widget.id ||
        old.dim != widget.dim ||
        old.audio != widget.audio ||
        old.size != widget.size) {
      _load();
    }
  }

  void _load() {
    _source?.removeListener(_listener);
    _source = null;
    _generation++;
    if (widget.size.isEmpty || !widget.size.isFinite) {
      return;
    }
    if (widget.id >= 13 && !widget.audio) {
      _draw(null);
    } else {
      _source =
          (widget.image ?? AssetImage(coverAsset(widget.id, widget.audio)))
              .resolve(ImageConfiguration.empty);
      _source!.addListener(_listener);
    }
  }

  void _received(ImageInfo info, bool sync) {
    _draw(info.image);
    info.dispose();
  }

  Future<void> _draw(ui.Image? source) async {
    final generation = _generation;
    final size = widget.size * .20;
    final recorder = ui.PictureRecorder();
    final canvas = Canvas(recorder);
    final bounds = Offset.zero & size;
    canvas.saveLayer(
      bounds,
      Paint()
        ..imageFilter = ui.ImageFilter.blur(
          sigmaX: 8.5,
          sigmaY: 8.5,
          tileMode: TileMode.clamp,
        ),
    );
    if (source == null) {
      JacketArt(widget.id).paint(canvas, size);
    } else {
      final slot = widget.audio ? widget.id : (widget.id - 1) % 6;
      final original = Rect.fromLTWH(
        0,
        0,
        source.width.toDouble(),
        source.height.toDouble(),
      );
      final w = original.width / 3, h = original.height / 2;
      final crop = widget.id == 0 && !widget.audio
          ? original
          : Rect.fromCenter(
              center: Offset((slot % 3 + .5) * w, (slot ~/ 3 + .5) * h),
              width: w / 1.012,
              height: h / 1.012,
            );
      canvas.drawImageRect(
        source,
        crop,
        bounds,
        Paint()..filterQuality = FilterQuality.low,
      );
    }
    canvas.restore();
    final picture = recorder.endRecording();
    try {
      final blur = await picture.toImage(size.width.ceil(), size.height.ceil());
      if (!mounted || generation != _generation) {
        blur.dispose();
        return;
      }
      final target = widget.size;
      final frame = Offset.zero & target;
      final composed = ui.PictureRecorder();
      final layer = Canvas(composed);
      layer.drawColor(const Color(0xff0a0a0b), BlendMode.src);
      layer.drawImageRect(
        blur,
        bounds,
        Rect.fromCenter(
          center: frame.center,
          width: target.width * 1.32,
          height: target.height * 1.32,
        ),
        Paint()..filterQuality = FilterQuality.low,
      );
      for (final gradient in const [
        LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [
            Color(0x440a0a0b),
            Color(0x160a0a0b),
            Color(0xc90a0a0b),
            Color(0xff0a0a0b),
          ],
          stops: [0, .42, .77, 1],
        ),
        LinearGradient(
          colors: [
            Color(0x700a0a0b),
            Color(0x000a0a0b),
            Color(0x000a0a0b),
            Color(0x700a0a0b),
          ],
          stops: [0, .44, .56, 1],
        ),
      ]) {
        layer.drawRect(frame, Paint()..shader = gradient.createShader(frame));
      }
      layer.drawColor(
        const Color(0xff0a0a0b).withValues(alpha: widget.dim),
        BlendMode.srcOver,
      );
      final photo = composed.endRecording();
      final ui.Image image;
      try {
        image = await photo.toImage(target.width.ceil(), target.height.ceil());
      } finally {
        photo.dispose();
        blur.dispose();
      }
      if (!mounted || generation != _generation) {
        image.dispose();
        return;
      }
      _image?.dispose();
      setState(() => _image = image);
    } finally {
      picture.dispose();
    }
  }

  @override
  void dispose() {
    _source?.removeListener(_listener);
    _image?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => RawImage(
    image: _image,
    fit: BoxFit.fill,
    filterQuality: FilterQuality.none,
  );
}
