import 'package:material_ui/material_ui.dart';

import '../../studio/jacket_art.dart';
import '../../ui/cover_light.dart';
import '../books.dart';
import '../presets.dart';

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

class Jacket extends StatelessWidget {
  const Jacket(
    this.id,
    this.width, {
    super.key,
    this.height,
    this.light = false,
    this.audio = false,
  });
  final int id;
  final double width;
  final double? height;
  final bool light, audio;
  @override
  Widget build(BuildContext context) {
    final radius = BorderRadius.circular(light ? 0 : width / 22);
    final slot = audio ? id : (id - 1) % 6;
    final image = Image.asset(
      coverAsset(id, audio),
      fit: light || id != 0 ? BoxFit.fill : BoxFit.cover,
      excludeFromSemantics: true,
    );
    return Semantics(
      label: books[id].title,
      image: true,
      child: Container(
        width: width,
        height: height ?? width / (id == 0 ? 0.71 : .68),
        decoration: BoxDecoration(
          borderRadius: radius,
          boxShadow: light
              ? null
              : [
                  BoxShadow(
                    color: Colors.black54,
                    blurRadius: width * .12,
                    offset: Offset(0, width * .04),
                  ),
                ],
        ),
        child: ClipRRect(
          borderRadius: radius,
          child: Stack(
            fit: StackFit.expand,
            children: [
              if (!audio && id == 0)
                image
              else if (id >= 13)
                CustomPaint(painter: JacketArt(id, lettering: !light))
              else
                Transform.scale(
                  scale: 1.012,
                  child: FractionallySizedBox(
                    widthFactor: 3,
                    heightFactor: 2,
                    alignment: Alignment((slot % 3) - 1, (slot ~/ 3) * 2 - 1),
                    child: image,
                  ),
                ),
              if (!light)
                DecoratedBox(
                  decoration: BoxDecoration(
                    borderRadius: radius,
                    border: Border.all(color: const Color(0x2bffffff)),
                    gradient: const LinearGradient(
                      colors: [
                        Colors.black45,
                        Colors.white24,
                        Colors.black38,
                        Colors.transparent,
                      ],
                      stops: [0, .02, .045, .07],
                    ),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

class Light extends StatelessWidget {
  const Light(this.id, {super.key, this.audio = false, this.dim = 0});
  final int id;
  final double dim;
  final bool audio;
  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: RepaintBoundary(
      child: LayoutBuilder(
        builder: (context, b) => id >= 13 && !audio
            ? CoverLight.fromArt(JacketArt(id), b.biggest, dim)
            : CoverLight.fromImage(
                AssetImage(coverAsset(id, audio)),
                b.biggest,
                dim,
                tile: audio
                    ? id
                    : id == 0
                    ? null
                    : (id - 1) % 6,
              ),
      ),
    ),
  );
}

typedef Open = void Function(Scene);
