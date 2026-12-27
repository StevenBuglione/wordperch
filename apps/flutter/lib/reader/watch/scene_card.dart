import 'package:material_ui/material_ui.dart';

import '../../data/films.dart';
import '../../kit.dart';
import '../front/couch/poster.dart';
import '../i18n/language.dart';
import 'couch_cards.dart';
import 'picture.dart';
import 'words.dart';

class Scenes {
  const Scenes(this.marks, this.reached);
  factory Scenes.of(VideoWork found, {Duration? now}) {
    final place = found.card.place;
    final reached = place == null
        ? 0
        : place.watched
        ? 1 << 40
        : place.positionMs;
    final here = now?.inMilliseconds ?? 0;
    return Scenes(found.marks, here > reached ? here : reached);
  }
  final List<VideoMark> marks;
  final int reached;

  int get count => marks.length;
  bool been(int index) => marks[index].startMs <= reached;
  Duration at(int index) => Duration(milliseconds: marks[index].startMs);

  int get here => hereAt(Duration(milliseconds: reached));
  int hereAt(Duration now) {
    final at = marks.lastIndexWhere(
      (mark) => mark.startMs <= now.inMilliseconds,
    );
    return at < 0 || at == marks.length - 1 && reached >= 1 << 40 ? 0 : at;
  }

  String name(ReaderStrings words, int index) => been(index)
      ? sceneName(words, marks[index], index)
      : words.watchScene(index + 1);
  String time(ReaderStrings words, int index) => sceneTime(words, marks[index]);
  String spoken(ReaderStrings words, int index) =>
      '${name(words, index)}, ${time(words, index)}';
}

class SoftFilm extends StatelessWidget {
  const SoftFilm(this.films, this.card, {this.light = .8, super.key});
  final Films films;
  final VideoCard card;
  final double light;

  @override
  Widget build(BuildContext context) {
    final one = FilmPicture.among(card.pictures, FilmPicture.backdrops);
    if (one == null) return const SizedBox.expand();
    return FutureBuilder(
      future: films.picture(card.work, one, Films.widths.first),
      builder: (context, found) => switch (found.data) {
        final image? => Image(
          image: ResizeImage(image, width: 7, height: 4),
          fit: BoxFit.fill,
          filterQuality: FilterQuality.high,
          gaplessPlayback: true,
          excludeFromSemantics: true,
          color: Color.from(alpha: 1, red: light, green: light, blue: light),
          colorBlendMode: BlendMode.modulate,
          errorBuilder: (_, _, _) => const SizedBox.expand(),
        ),
        null => const SizedBox.expand(),
      },
    );
  }
}

class SceneCard extends StatelessWidget {
  const SceneCard(
    this.films,
    this.card,
    this.scenes,
    this.index, {
    this.now,
    super.key,
  });
  final Films films;
  final VideoCard card;
  final Scenes scenes;
  final int index;
  final int? now;

  static const _size = WideCard.scene;

  @override
  Widget build(BuildContext context) => PosterFrame(
    width: _size.width,
    height: _size.height,
    child: SceneFace(
      films,
      card,
      scenes,
      index,
      now: index == now,
      number: 78,
      title: 25,
      note: 22,
      edge: 22,
    ),
  );
}

class SceneFace extends StatelessWidget {
  const SceneFace(
    this.films,
    this.card,
    this.scenes,
    this.index, {
    required this.now,
    required this.number,
    required this.title,
    required this.note,
    required this.edge,
    this.named = true,
    super.key,
  });
  final Films films;
  final VideoCard card;
  final Scenes scenes;
  final int index;
  final bool now, named;
  final double number, title, note, edge;

  @override
  Widget build(BuildContext context) {
    final words = context.words, been = scenes.been(index);
    return Stack(
      fit: StackFit.expand,
      children: [
        const ColoredBox(color: Color(0xff1c1c20)),
        if (been) SoftFilm(films, card, light: .62),
        PositionedDirectional(
          start: edge,
          top: edge * .4,
          child: MediaQuery.withNoTextScaling(
            child: text(
              '${index + 1}',
              number,
              weight: FontWeight.w800,
              tracking: -number * .04,
              height: 1.15,
              color: Colors.white.withValues(alpha: been ? .95 : .6),
            ),
          ),
        ),
        if (named)
          PositionedDirectional(
            start: edge,
            end: edge,
            bottom: edge * .8,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                if (been)
                  text(
                    scenes.name(words, index),
                    title,
                    weight: FontWeight.w600,
                    tracking: -.3,
                    color: Colors.white,
                    lines: 1,
                  ),
                text(
                  now ? words.watchNow : scenes.time(words, index),
                  note,
                  color: Colors.white.withValues(alpha: .84),
                  lines: 1,
                ),
              ],
            ),
          ),
      ],
    );
  }
}
