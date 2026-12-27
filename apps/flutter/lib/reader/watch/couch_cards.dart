import 'package:material_ui/material_ui.dart';

import '../../data/films.dart';
import '../../domain/cover_title.dart';
import '../../kit.dart';
import '../../ui/couch/bands.dart';
import '../../ui/couch/lane.dart';
import '../../ui/wp_glyph.dart';
import '../artwork.dart';
import '../front/couch/look.dart';
import '../front/couch/poster.dart';
import '../front/covers_once_still.dart';
import '../i18n/language.dart';
import 'picture.dart';
import 'words.dart';

class WideCard extends StatelessWidget {
  const WideCard({
    required this.picture,
    required this.size,
    this.over,
    this.title,
    this.note,
    this.share,
    this.tick = false,
    super.key,
  });
  final Widget? picture;
  final Size size;
  final String? over, title, note;
  final double? share;
  final bool tick;

  static const home = Size(560, 315);
  static const episode = Size(440, 248);
  static const scene = Size(380, 214);

  @override
  Widget build(BuildContext context) => PosterFrame(
    width: size.width,
    height: size.height,
    child: Stack(
      fit: StackFit.expand,
      children: [
        if (picture case final shown?)
          CoversOnceStill(
            ready: false,
            waiting: (_) => const SizedBox.expand(),
            child: (_) => shown,
          ),
        if (title != null || note != null || share != null) const FilmShade(),
        if (tick)
          const Positioned(
            top: 16,
            right: 16,
            child: WpGlyph(Icons.check, size: 30, color: Colors.white),
          ),
        Positioned(
          left: 22,
          right: 22,
          bottom: 20,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              if (over case final line?)
                text(
                  line,
                  21,
                  weight: FontWeight.w600,
                  color: Colors.white.withValues(alpha: .78),
                  lines: 1,
                ),
              if (title case final line?)
                text(
                  line,
                  27,
                  weight: FontWeight.w600,
                  tracking: -.4,
                  color: Colors.white,
                  lines: 1,
                ),
              _foot(),
            ],
          ),
        ),
      ],
    ),
  );

  Widget _foot() {
    final said = switch (note) {
      final line? => text(
        line,
        22,
        color: Colors.white.withValues(alpha: .86),
        lines: 1,
      ),
      null => null,
    };
    if (share case final part?) {
      return Padding(
        padding: const EdgeInsets.only(top: 8),
        child: Row(
          spacing: 14,
          children: [
            FilmBar(part, width: 110, height: 6),
            if (said != null) Flexible(child: said),
          ],
        ),
      );
    }
    return said ?? const SizedBox.shrink();
  }
}

WideCard watchingCard(
  BuildContext context,
  Films films,
  VideoCard card, {
  Size size = WideCard.home,
}) {
  final words = context.words;
  return WideCard(
    picture: FilmPicture.wide(films, card, width: size.width),
    size: size,
    over: card.within?.long(words),
    title: filmName(words, card),
    share: card.share,
    note: card.note(words),
  );
}

WideCard episodeCard(BuildContext context, Films films, VideoCard card) {
  final words = context.words;
  final number = card.within?.episode;
  return WideCard(
    picture: FilmPicture.wide(films, card, width: WideCard.episode.width),
    size: WideCard.episode,
    over: number == null ? null : words.watchEpisode(number),
    title: card.title,
    share: card.share,
    note: card.left(words) ?? card.length(words),
    tick: card.seen,
  );
}

class FilmPoster extends StatelessWidget {
  const FilmPoster(this.films, this.card, this.width, {super.key});
  final Films films;
  final VideoCard card;
  final double width;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final plain = PlainCover(coverTitle(card.title), width);
    final says =
        card.left(words) ??
        [
          if (card.year case final year?) '$year',
          ?card.length(words),
        ].join(' · ');
    return PosterFrame(
      width: width,
      says: says.isEmpty ? null : says,
      over: switch (card.share) {
        final part? => FilmBar(part, height: 5),
        null => null,
      },
      child: CoversOnceStill(
        ready: false,
        waiting: (_) => const SizedBox.expand(),
        child: (_) => FilmPicture(
          films,
          card.work,
          card.pictures,
          kinds: FilmPicture.posters,
          width: width,
          missing: plain,
        ),
      ),
    );
  }
}

class FilmLane extends StatelessWidget {
  const FilmLane(
    this.title, {
    required this.count,
    required this.size,
    required this.name,
    required this.open,
    required this.cell,
    this.hold,
    this.start = 0,
    this.keeps = false,
    this.room = 118,
    this.below = 80,
    this.memory,
    this.id,
    super.key,
  });
  final Object? Function(int index)? id;
  final String? title;
  final int count, start;
  final bool keeps;
  final Size size;
  final double room, below;
  final String Function(int index) name;
  final ValueChanged<int> open;
  final CouchHold? hold;
  final CouchCell cell;
  final Object? memory;

  @override
  Widget build(BuildContext context) => Padding(
    padding: EdgeInsets.only(bottom: below),
    child: CouchBand(
      room: room,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (title case final line?) CouchHeading(line),
          CouchShelf(
            memory: memory ?? title!,
            start: start,
            keeps: keeps,
            count: count,
            width: size.width,
            height: size.height,
            name: name,
            open: open,
            hold: hold,
            id: id,
            cell: cell,
          ),
        ],
      ),
    ),
  );
}
