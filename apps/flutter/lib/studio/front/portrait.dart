import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import 'lives.dart';

class Portraits extends InheritedWidget {
  const Portraits(this.pictures, {required super.child, super.key});
  final Map<String, ui.Image> pictures;

  static ui.Image? of(BuildContext context, Portrait? portrait) => context
      .dependOnInheritedWidgetOfExactType<Portraits>()
      ?.pictures[portrait?.file];

  @override
  bool updateShouldNotify(Portraits old) => old.pictures != pictures;
}

class PortraitAcross extends StatelessWidget {
  const PortraitAcross(this.picture, {super.key});
  final ui.Image picture;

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
    child: RawImage(
      image: picture,
      fit: BoxFit.cover,
      alignment: const Alignment(0, -.5),
    ),
  );
}

class RoundPortrait extends StatelessWidget {
  const RoundPortrait(this.picture, this.size, {super.key});
  final ui.Image picture;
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
        child: Transform.scale(
          scale: 1.2,
          alignment: const Alignment(0, -.5),
          child: RawImage(
            image: picture,
            fit: BoxFit.cover,
            alignment: const Alignment(0, -.62),
          ),
        ),
      ),
    ),
  );
}
