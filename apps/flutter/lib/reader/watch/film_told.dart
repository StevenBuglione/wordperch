import 'package:material_ui/material_ui.dart';

import '../../data/films.dart';
import '../../kit.dart';
import '../i18n/language.dart';
import '../tv/pause/cards.dart';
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
  Widget build(BuildContext context) => Row(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    spacing: 36,
    children: [
      if (_pictured)
        AspectRatio(
          aspectRatio: 16 / 9,
          child: ClipRRect(
            borderRadius: BorderRadius.circular(24),
            child: FilmPicture.wide(films, card, width: 420),
          ),
        ),
      Expanded(child: _words(context)),
    ],
  );

  Widget _words(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      _line(card.title, 34, FontWeight.w700),
      gap(4),
      _line(_facts(context.words).join('  ·  '), 25, FontWeight.w600),
      gap(12),
      if (about.summary case final summary?)
        Expanded(
          child: MediaQuery.withClampedTextScaling(
            maxScaleFactor: 1.15,
            child: text(
              summary,
              27,
              height: 1.36,
              color: white.withValues(alpha: .86),
              lines: 3,
            ),
          ),
        ),
    ],
  );

  Widget _line(String said, double size, FontWeight weight) => FittedWords(
    said,
    size,
    weight: weight,
    height: 1.25,
    lines: 1,
    book: false,
  );
}
