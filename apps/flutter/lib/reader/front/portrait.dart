import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../library_session.dart';

class Portraits {
  Portraits._(this._session);
  factory Portraits.of(LibrarySession session) =>
      _all[session] ??= Portraits._(session);

  static final _all = Expando<Portraits>();
  static const _most = 160;
  final LibrarySession _session;
  final _known = <(String, String, bool), ValueNotifier<PortraitPicture>>{};

  ValueListenable<PortraitPicture> watch(
    String author,
    String version, {
    bool small = false,
  }) {
    final key = (author, version, small);
    final found = _known.remove(key);
    if (found != null) return _known[key] = found;
    if (_known.length >= _most) _known.remove(_known.keys.first);
    final picture = _known[key] = ValueNotifier(const PortraitPicture());
    unawaited(_read(key, picture));
    return picture;
  }

  Future<void> _read(
    (String, String, bool) key,
    ValueNotifier<PortraitPicture> picture,
  ) async {
    Uint8List? bytes;
    try {
      bytes = await _session.browse.portrait(key.$1, key.$2, small: key.$3);
    } on Object catch (_) {
      _known.remove(key);
    }
    picture.value = PortraitPicture(
      image: bytes == null ? null : MemoryImage(bytes),
      settled: true,
    );
  }
}

class PortraitPicture {
  const PortraitPicture({this.image, this.settled = false});
  final ImageProvider? image;
  final bool settled;
}

class PortraitAcross extends StatelessWidget {
  const PortraitAcross(this.picture, {super.key});
  final ImageProvider picture;

  @override
  Widget build(BuildContext context) => ShaderMask(
    blendMode: BlendMode.dstIn,
    shaderCallback: (box) => const LinearGradient(
      begin: Alignment.topCenter,
      end: Alignment.bottomCenter,
      colors: [
        Color(0x40ffffff),
        Colors.white,
        Colors.white,
        Color(0x40ffffff),
        Color(0x00ffffff),
      ],
      stops: [.02, .22, .46, .72, .95],
    ).createShader(box),
    child: PortraitImage(picture, const Alignment(0, -.5)),
  );
}

class PortraitImage extends StatelessWidget {
  const PortraitImage(this.picture, this.alignment, {super.key});
  final ImageProvider picture;
  final Alignment alignment;

  @override
  Widget build(BuildContext context) => Image(
    image: picture,
    fit: BoxFit.cover,
    alignment: alignment,
    excludeFromSemantics: true,
    gaplessPlayback: true,
    errorBuilder: (_, _, _) => const SizedBox.expand(),
    frameBuilder: (context, child, frame, ready) => AnimatedOpacity(
      opacity: ready || frame != null ? 1 : 0,
      duration: ready ? Duration.zero : motion(context, 240),
      child: child,
    ),
  );
}

class PortraitFace extends StatelessWidget {
  const PortraitFace(
    this.session,
    this.author,
    this.version,
    this.size, {
    required this.otherwise,
    this.around,
    super.key,
  });
  final LibrarySession session;
  final String author;
  final String? version;
  final double size;
  final Widget otherwise;
  final Widget Function(Widget face)? around;

  @override
  Widget build(BuildContext context) => switch (version) {
    null => otherwise,
    final version => ValueListenableBuilder(
      valueListenable: Portraits.of(
        session,
      ).watch(author, version, small: true),
      builder: (context, picture, _) {
        if (picture.settled && picture.image == null) return otherwise;
        final face = RoundPortrait(switch (picture.image) {
          final image? => ResizeImage(
            image,
            width: (size * MediaQuery.devicePixelRatioOf(context)).ceil(),
            policy: ResizeImagePolicy.fit,
          ),
          null => null,
        }, size);
        return around?.call(face) ?? face;
      },
    ),
  };
}

class RoundPortrait extends StatelessWidget {
  const RoundPortrait(this.picture, this.size, {super.key});
  final ImageProvider? picture;
  final double size;

  @override
  Widget build(BuildContext context) => SizedBox.square(
    dimension: size,
    child: DecoratedBox(
      position: DecorationPosition.foreground,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        border: Border.all(
          width: .6,
          color: Tones.of(context).ink.withValues(alpha: .18),
        ),
      ),
      child: ClipOval(
        child: ColoredBox(
          color: tabFill(Tones.of(context)),
          child: switch (picture) {
            final face? => Transform.scale(
              scale: 1.2,
              alignment: const Alignment(0, -.5),
              child: PortraitImage(face, const Alignment(0, -.62)),
            ),
            null => null,
          },
        ),
      ),
    ),
  );
}
