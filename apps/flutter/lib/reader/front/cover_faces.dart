import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/cover_size.dart';
import '../../kit.dart';
import '../../ui/book_cloth.dart';
import '../../ui/cover_colors.dart';
import '../library_session.dart';

class CoverFace {
  const CoverFace({this.shape = 2 / 3, this.hue, this.missing = false});
  final double shape;
  final HSLColor? hue;
  final bool missing;

  Color tint(BuildContext context, String title) {
    final base = missing
        ? HSLColor.fromColor(BookCloth.of(title).ground)
        : hue ?? const HSLColor.fromAHSL(1, 32, .06, .5);
    final canvas = Tones.of(context).canvas;
    if (Tones.of(context) == Tones.paper) {
      final pale = base
          .withSaturation(math.min(base.saturation, .4))
          .withLightness(.78);
      return Color.lerp(canvas, pale.toColor(), .46)!;
    }
    return base
        .withSaturation(math.min(base.saturation, .46))
        .withLightness(.2)
        .toColor();
  }
}

class CoverFaces {
  CoverFaces._(this._session);
  factory CoverFaces.of(LibrarySession session) =>
      _all[session] ??= CoverFaces._(session);

  static final _all = Expando<CoverFaces>();
  static const _most = 4000;
  final LibrarySession _session;
  final _known = <String, ValueNotifier<CoverFace?>>{};
  final _shapes = <String, ValueNotifier<CoverFace?>>{};

  static final _plain = ValueNotifier<CoverFace?>(
    const CoverFace(missing: true),
  );

  static double? shapeOf(LibrarySession session, CatalogBook book) =>
      CoverFaces.of(session).watch(CoverRef.of(book)).value?.shape;

  bool knows(CoverRef book) =>
      _known.containsKey(book.id) || _shapes.containsKey(book.id);

  ValueListenable<CoverFace?> watchShape(CoverRef book) {
    if (book.drawn) return _plain;
    final id = book.id;
    if (_shapes[id] case final found?) return found;
    if (_known[id] case final found? when found.value != null) return found;
    if (_shapes.length >= _most) _shapes.remove(_shapes.keys.first);
    final face = _shapes[id] = ValueNotifier(null);
    unawaited(_measure(id, face));
    return face;
  }

  Future<void> _measure(String id, ValueNotifier<CoverFace?> face) async {
    final cover = await _session.cover(id, CoverSize.tint);
    if (cover == null) {
      face.value = const CoverFace(missing: true);
      return;
    }
    try {
      final buffer = await ui.ImmutableBuffer.fromUint8List(cover.bytes);
      final picture = await ui.ImageDescriptor.encoded(buffer);
      final shape = picture.width / picture.height;
      picture.dispose();
      buffer.dispose();
      face.value = CoverFace(shape: shape.clamp(.2, 5));
    } on Object catch (_) {
      face.value = const CoverFace(missing: true);
    }
  }

  ValueListenable<CoverFace?> watch(CoverRef book) {
    if (book.drawn) return _plain;
    final id = book.id;
    final found = _known[id];
    if (found != null) return found;
    if (_known.length >= _most) _known.remove(_known.keys.first);
    final face = _known[id] = ValueNotifier(null);
    unawaited(_read(id, face));
    return face;
  }

  void again(String id) {
    if (_known[id] case final face?) unawaited(_read(id, face));
    if (_shapes[id] case final face?) unawaited(_measure(id, face));
  }

  Future<void> _read(String id, ValueNotifier<CoverFace?> face) async {
    final cover = await _session.cover(id, CoverSize.tint);
    if (cover == null) {
      face.value = const CoverFace(missing: true);
      return;
    }
    final stream = ResizeImage(
      cover,
      width: 96,
      policy: ResizeImagePolicy.fit,
    ).resolve(ImageConfiguration.empty);
    late final ImageStreamListener listener;
    listener = ImageStreamListener(
      (info, _) async {
        stream.removeListener(listener);
        final colors = await CoverColors.resolve(cover, info.image);
        final shape = info.image.width / info.image.height;
        info.dispose();
        face.value = CoverFace(shape: shape.clamp(.2, 5), hue: colors?.primary);
      },
      onError: (_, _) {
        stream.removeListener(listener);
        face.value = const CoverFace(missing: true);
      },
    );
    stream.addListener(listener);
  }
}

class CoverTinted extends StatelessWidget {
  const CoverTinted(this.session, this.book, this.builder, {super.key});
  final LibrarySession session;
  final CoverRef? book;
  final Widget Function(BuildContext context, Color tint) builder;

  @override
  Widget build(BuildContext context) {
    final source = book;
    final plain = tabFill(Tones.of(context));
    if (source == null) return builder(context, plain);
    return ValueListenableBuilder(
      valueListenable: CoverFaces.of(session).watch(source),
      builder: (context, face, _) => TweenAnimationBuilder<Color?>(
        tween: ColorTween(end: face?.tint(context, source.title) ?? plain),
        duration: motion(context, 280),
        builder: (context, tint, _) => builder(context, tint ?? plain),
      ),
    );
  }
}
