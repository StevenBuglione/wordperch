import 'dart:async';
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import 'cover_colors.dart';
import 'cover_wash.dart';
import 'light_ceiling.dart';
import 'tones.dart';

const _spot = <double>[
  2.02,
  -.54,
  -.05,
  0,
  2,
  -.17,
  1.69,
  -.05,
  0,
  2,
  -.17,
  -.54,
  2.18,
  0,
  2,
  0,
  0,
  0,
  1,
  0,
];

const _vivid = <double>[
  1.51,
  -.38,
  -.04,
  0,
  4,
  -.12,
  1.25,
  -.04,
  0,
  4,
  -.12,
  -.38,
  1.59,
  0,
  4,
  0,
  0,
  0,
  1,
  0,
];

const _plain = [
  1.0,
  0.0,
  0.0,
  0.0,
  0.0,
  0.0,
  1.0,
  0.0,
  0.0,
  0.0,
  0.0,
  0.0,
  1.0,
  0.0,
  0.0,
  0.0,
  0.0,
  0.0,
  1.0,
  0.0,
];

class CoverLight extends StatefulWidget {
  const CoverLight.fromImage(
    this.image,
    this.size,
    this.dim, {
    super.key,
    this.tile,
    this.colorSource,
    this.detailsScroll,
    this.playing = false,
    this.immersive = false,
    this.spotlight = false,
    this.immediate = false,
    this.soft = false,
    this.ground = base,
    this.ceiling,
    this.subject,
  }) : art = null;
  const CoverLight.fromArt(this.art, this.size, this.dim, {super.key})
    : colorSource = null,
      detailsScroll = null,
      playing = false,
      immersive = false,
      spotlight = false,
      immediate = false,
      soft = false,
      tile = null,
      ground = base,
      ceiling = null,
      subject = null,
      image = null;
  final ImageProvider? image;
  final CustomPainter? art;
  final int? tile;
  final MemoryImage? colorSource;
  final ScrollController? detailsScroll;
  final bool playing;
  final bool immersive, spotlight, immediate, soft;
  final Size size;
  final double dim;
  final double? ceiling;
  final Color ground;
  final Object? subject;

  Object get _picture => switch (image) {
    ResizeImage(
      :final imageProvider,
      :final width,
      :final height,
      :final policy,
    ) =>
      (imageProvider, width, height, policy, colorSource),
    _ => (image, art, colorSource),
  };

  Object get _drawing =>
      (size, dim, ceiling, ground, immersive, spotlight, soft, tile);

  @override
  State<CoverLight> createState() => _CoverLight();
}

class _CoverLight extends State<CoverLight> {
  late final _listener = ImageStreamListener(_received);
  ImageStream? _source;
  ui.Image? _image;
  CoverColors? _colors;
  int _generation = 0;

  static final _standing = <_CoverLight>{};

  @override
  void initState() {
    super.initState();
    final alike = widget.subject == null
        ? null
        : _standing
              .where(
                (one) =>
                    one._image != null &&
                    one.widget.subject == widget.subject &&
                    one.widget._drawing == widget._drawing,
              )
              .firstOrNull;
    _standing.add(this);
    _image = alike?._image?.clone();
    _colors = alike?._colors;
    if (alike == null ||
        alike.widget._picture != widget._picture ||
        widget.colorSource != null && _colors == null) {
      _load();
    }
  }

  @override
  void didUpdateWidget(CoverLight old) {
    super.didUpdateWidget(old);
    if (old.colorSource != widget.colorSource &&
        (widget.subject == null || old.subject != widget.subject)) {
      _colors = null;
    }
    if (old._picture != widget._picture || old._drawing != widget._drawing) {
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
    if (widget.art != null) {
      unawaited(_draw(null));
    } else {
      _source = widget.image!.resolve(ImageConfiguration.empty);
      _source!.addListener(_listener);
    }
  }

  void _received(ImageInfo info, bool sync) {
    if (widget.colorSource case final cover?) {
      final generation = _generation;
      unawaited(
        CoverColors.resolve(cover, info.image).then((colors) {
          if (mounted &&
              generation == _generation &&
              colors != null &&
              _colors != colors) {
            setState(() => _colors = colors);
          }
        }),
      );
    }
    unawaited(_draw(info.image, immediate: sync && widget.immediate));
    info.dispose();
  }

  Future<void> _draw(ui.Image? source, {bool immediate = false}) async {
    final generation = _generation;
    final size = widget.size * (widget.soft ? .05 : .20);
    final recorder = ui.PictureRecorder();
    final canvas = Canvas(recorder);
    final bounds = Offset.zero & size;
    canvas.saveLayer(
      bounds,
      Paint()
        ..imageFilter = ui.ImageFilter.blur(
          sigmaX: widget.soft ? 7 : 8.5,
          sigmaY: widget.soft ? 7 : 8.5,
          tileMode: TileMode.clamp,
        ),
    );
    if (source == null) {
      widget.art!.paint(canvas, size);
    } else {
      final slot = widget.tile ?? 0;
      final original = Rect.fromLTWH(
        0,
        0,
        source.width.toDouble(),
        source.height.toDouble(),
      );
      final w = original.width / 3, h = original.height / 2;
      final crop = widget.tile == null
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
      final blur = immediate
          ? picture.toImageSync(size.width.ceil(), size.height.ceil())
          : await picture.toImage(size.width.ceil(), size.height.ceil());
      if (!mounted || generation != _generation) {
        blur.dispose();
        return;
      }
      final target = widget.size;
      final frame = Offset.zero & target;
      final composed = ui.PictureRecorder();
      final layer = Canvas(composed);
      final spot = widget.spotlight;
      var matrix = spot
          ? _spot
          : widget.immersive || widget.dim < .2
          ? _vivid
          : null;
      if (widget.ceiling case final ceiling?) {
        final pixels = await blur.toByteData();
        if (pixels == null || !mounted || generation != _generation) {
          blur.dispose();
          return;
        }
        matrix ??= _plain;
        matrix = scaled(matrix, scaleUnder(ceiling, pixels, matrix));
      }
      final ground = spot ? phoneCanvas : widget.ground;
      layer.drawColor(ground, BlendMode.src);
      layer.drawImageRect(
        blur,
        bounds,
        Rect.fromCenter(
          center: spot
              ? Offset(target.width / 2, target.height * .285)
              : frame.center,
          width: target.width * (spot ? 1.12 : 1.32),
          height: target.height * (spot ? .85 : 1.32),
        ),
        Paint()
          ..filterQuality = widget.soft
              ? FilterQuality.medium
              : FilterQuality.low
          ..colorFilter = matrix == null ? null : ColorFilter.matrix(matrix),
      );
      for (final gradient
          in spot
              ? const [
                  RadialGradient(
                    center: Alignment(0, -.4),
                    radius: .75,
                    colors: [
                      Color(0x00000000),
                      Color(0x19000000),
                      Color(0x99000000),
                    ],
                    stops: [0, .42, 1],
                  ),
                  LinearGradient(
                    begin: Alignment.topCenter,
                    end: Alignment.bottomCenter,
                    colors: [
                      Color(0x24000000),
                      Color(0x00000000),
                      Color(0x99000000),
                      phoneCanvas,
                    ],
                    stops: [0, .29, .525, .70],
                  ),
                ]
              : widget.immersive
              ? const [
                  LinearGradient(
                    begin: Alignment.topCenter,
                    end: Alignment.bottomCenter,
                    colors: [
                      Color(0x33000000),
                      Color(0x09000000),
                      Color(0x64120e16),
                      Color(0x9c000000),
                    ],
                    stops: [0, .31, .64, 1],
                  ),
                ]
              : [
                  LinearGradient(
                    begin: Alignment.topCenter,
                    end: Alignment.bottomCenter,
                    colors: [
                      const Color(0x440a0a0b),
                      const Color(0x160a0a0b),
                      ground == base
                          ? const Color(0xfa060607)
                          : ground.withValues(alpha: .98),
                      ground,
                    ],
                    stops: const [0, .34, .7, 1],
                  ),
                  LinearGradient(
                    colors: [
                      ground.withAlpha(0x70),
                      ground.withAlpha(0),
                      ground.withAlpha(0),
                      ground.withAlpha(0x70),
                    ],
                    stops: const [0, .44, .56, 1],
                  ),
                ]) {
        layer.drawRect(frame, Paint()..shader = gradient.createShader(frame));
      }
      layer.drawColor(ground.withValues(alpha: widget.dim), BlendMode.srcOver);
      final photo = composed.endRecording();
      final ui.Image image;
      try {
        image = immediate
            ? photo.toImageSync(target.width.ceil(), target.height.ceil())
            : await photo.toImage(target.width.ceil(), target.height.ceil());
      } finally {
        photo.dispose();
        blur.dispose();
      }
      if (!mounted || generation != _generation) {
        image.dispose();
        return;
      }
      _image?.dispose();
      if (immediate) {
        _image = image;
      } else {
        setState(() => _image = image);
      }
    } finally {
      picture.dispose();
    }
  }

  @override
  void dispose() {
    _standing.remove(this);
    _source?.removeListener(_listener);
    _image?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final image = RawImage(
      image: _image,
      fit: BoxFit.fill,
      filterQuality: FilterQuality.none,
    );
    final light = switch (_colors) {
      final colors? => CoverWash(
        colors: colors,
        detailsScroll: widget.detailsScroll,
        playing: widget.playing,
        immersive: widget.immersive,
        dim: widget.dim,
        child: image,
      ),
      _ => image,
    };
    if (!widget.immediate || MediaQuery.disableAnimationsOf(context)) {
      return light;
    }
    return AnimatedOpacity(
      duration: const Duration(milliseconds: 260),
      curve: Curves.easeOut,
      opacity: _image == null ? 0 : 1,
      child: light,
    );
  }
}
