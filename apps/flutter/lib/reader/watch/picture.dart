import 'package:material_ui/material_ui.dart';

import '../../data/films.dart';
import '../../kit.dart';
import '../../ui/ground.dart';

class FilmPicture extends StatefulWidget {
  const FilmPicture(
    this.films,
    this.work,
    this.pictures, {
    required this.kinds,
    required this.width,
    this.missing = const SizedBox.expand(),
    this.at = Alignment.center,
    super.key,
  });
  FilmPicture.wide(
    Films films,
    VideoCard card, {
    required double width,
    Widget missing = const SizedBox.expand(),
    Alignment at = Alignment.center,
    Key? key,
  }) : this(
         films,
         card.work,
         card.pictures,
         kinds: card.kind == VideoKind.episode ? stills : backdrops,
         width: width,
         missing: missing,
         at: at,
         key: key,
       );
  final Films films;
  final String work;
  final List<VideoPicture> pictures;
  final List<VideoPictureKind> kinds;
  final double width;
  final Widget missing;
  final Alignment at;

  static const backdrops = [
    VideoPictureKind.backdrop,
    VideoPictureKind.still,
    VideoPictureKind.poster,
  ];
  static const stills = [
    VideoPictureKind.still,
    VideoPictureKind.backdrop,
    VideoPictureKind.poster,
  ];
  static const posters = [VideoPictureKind.poster];

  static VideoPicture? among(
    List<VideoPicture> pictures,
    List<VideoPictureKind> kinds,
  ) {
    for (final kind in kinds) {
      for (final one in pictures) {
        if (one.kind == kind) return one;
      }
    }
    return null;
  }

  @override
  State<FilmPicture> createState() => _FilmPictureState();
}

class _FilmPictureState extends State<FilmPicture> {
  Future<MemoryImage?>? _picture;
  MemoryImage? _ready;
  (String, String?, int)? _asked;

  void _ask(BuildContext context) {
    final one = FilmPicture.among(widget.pictures, widget.kinds);
    final width = Films.widthFor(
      widget.width * MediaQuery.devicePixelRatioOf(context),
    );
    final asks = (widget.work, one?.version, width);
    if (asks == _asked) return;
    _asked = asks;
    _ready = one == null ? null : widget.films.drawn(widget.work, one, width);
    _picture = one == null
        ? null
        : widget.films.picture(widget.work, one, width);
  }

  @override
  Widget build(BuildContext context) {
    _ask(context);
    final picture = _picture;
    if (picture == null) return widget.missing;
    return FutureBuilder(
      future: picture,
      initialData: _ready,
      builder: (context, found) => switch (found.data) {
        final image? => Image(
          image: image,
          fit: BoxFit.cover,
          alignment: widget.at,
          width: double.infinity,
          height: double.infinity,
          gaplessPlayback: true,
          excludeFromSemantics: true,
          errorBuilder: (_, _, _) => widget.missing,
        ),
        null when found.connectionState == ConnectionState.done =>
          widget.missing,
        null => const SizedBox.expand(),
      },
    );
  }
}

class FilmBar extends StatelessWidget {
  const FilmBar(
    this.share, {
    this.width,
    this.height = 4,
    this.ink = Colors.white,
    super.key,
  });
  final double share, height;
  final double? width;
  final Color ink;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: SizedBox(
      width: width,
      height: height,
      child: ClipRRect(
        borderRadius: BorderRadius.circular(height),
        child: LinearProgressIndicator(
          value: share,
          minHeight: height,
          backgroundColor: ink.withValues(alpha: .3),
          color: ink,
        ),
      ),
    ),
  );
}

class FilmShade extends StatelessWidget {
  const FilmShade({super.key});

  static const _down = [
    Color(0xd9000000),
    Color(0x80000000),
    Color(0x00000000),
  ];

  @override
  Widget build(BuildContext context) => const AnnotatedRegion(
    value: FootGround(.02),
    child: DecoratedBox(
      decoration: BoxDecoration(
        gradient: LinearGradient(
          begin: Alignment.bottomCenter,
          end: Alignment.topCenter,
          colors: _down,
          stops: [0, .35, .75],
        ),
      ),
    ),
  );
}

class FilmBadge extends StatelessWidget {
  const FilmBadge(this.line, this.size, {super.key});
  final String line;
  final double size;

  @override
  Widget build(BuildContext context) => Container(
    padding: EdgeInsets.symmetric(horizontal: size * .6, vertical: size * .26),
    decoration: BoxDecoration(
      color: Tones.of(context).ink.withValues(alpha: .17),
      borderRadius: BorderRadius.circular(size * .52),
    ),
    child: text(
      line,
      size,
      weight: FontWeight.w600,
      tracking: -.2,
      align: TextAlign.center,
    ),
  );
}
