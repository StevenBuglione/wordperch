import 'package:material_ui/material_ui.dart';

import '../../data/films.dart';
import '../i18n/language.dart';
import '../tv/pause/info.dart';
import 'picture.dart';
import 'words.dart';

class FilmTold extends StatelessWidget {
  const FilmTold(this.films, this.about, {super.key});
  final Films films;
  final VideoWork about;

  VideoCard get card => about.card;

  List<String> _facts(ReaderStrings words) => switch (card.within) {
    final within? => [?within.long(words), ?card.length(words)],
    null => filmFacts(words, about),
  };

  bool get _pictured =>
      FilmPicture.among(card.pictures, const [
        VideoPictureKind.still,
        VideoPictureKind.backdrop,
      ]) !=
      null;

  @override
  Widget build(BuildContext context) => PauseFacts(
    _pictured
        ? AspectRatio(
            aspectRatio: 16 / 9,
            child: ClipRRect(
              borderRadius: BorderRadius.circular(24),
              child: FilmPicture.wide(films, card, width: 420),
            ),
          )
        : null,
    card.title,
    _facts(context.words).join('  ·  '),
    about.summary,
  );
}
