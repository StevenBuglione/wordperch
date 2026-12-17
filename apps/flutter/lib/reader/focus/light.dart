import 'dart:ui' as ui;
import 'package:flutter/material.dart';
import '../../kit.dart';
import '../device_style.dart';
import '../library_session.dart';

/// ReaderChrome.PlayerLight uses two quiet pools of the cover's mean colour.
/// Only sample a 24-pixel thumbnail, once per cached cover.
class PlayerLight extends StatelessWidget {
  const PlayerLight(this.session, this.bookId, {super.key});
  final LibrarySession session;
  final String bookId;
  static final _tints = Expando<Future<Color?>>();

  static Future<Color?> _average(Future<MemoryImage?> cover) async {
    final image = await cover;
    if (image == null) return null;
    final buffer = await ui.ImmutableBuffer.fromUint8List(image.bytes);
    final codec = await ui.instantiateImageCodecWithSize(
      buffer,
      getTargetSize: (w, h) =>
          ui.TargetImageSize(width: 24, height: (24 * h ~/ w).clamp(8, 64)),
    );
    try {
      final frame = await codec.getNextFrame();
      try {
        final pixels = await frame.image.toByteData();
        if (pixels == null) return null;
        final n = pixels.lengthInBytes ~/ 4;
        var red = 0, green = 0, blue = 0;
        for (var i = 0; i < n * 4; i += 4) {
          red += pixels.getUint8(i);
          green += pixels.getUint8(i + 1);
          blue += pixels.getUint8(i + 2);
        }
        return Color.fromARGB(255, red ~/ n, green ~/ n, blue ~/ n);
      } finally {
        frame.image.dispose();
      }
    } finally {
      codec.dispose();
    }
  }

  @override
  Widget build(BuildContext context) {
    if (AccessScope.opaque(context) ||
        StyleScope.of(context)?.settings.chrome.enabled('ambient') == false) {
      return const SizedBox.shrink();
    }
    final cover = session.cover(bookId);
    final opacity = Tones.of(context) == Tones.dark ? .25 : .11;
    return IgnorePointer(
      child: FutureBuilder<Color?>(
        key: ObjectKey(cover),
        future: _tints[cover] ??= _average(cover),
        builder: (context, result) {
          final tint = result.data;
          if (tint == null) return const SizedBox.shrink();
          Color shade(double scale) => tint.withValues(alpha: scale * opacity);
          return DecoratedBox(
            decoration: BoxDecoration(
              gradient: RadialGradient(
                center: const Alignment(-.76, 1.16),
                radius: .72,
                stops: const [0, .55, 1],
                colors: [shade(1), shade(.46), shade(0)],
              ),
            ),
            child: DecoratedBox(
              decoration: BoxDecoration(
                gradient: RadialGradient(
                  center: const Alignment(.68, -1),
                  radius: .49,
                  colors: [shade(.48), shade(0)],
                ),
              ),
            ),
          );
        },
      ),
    );
  }
}
