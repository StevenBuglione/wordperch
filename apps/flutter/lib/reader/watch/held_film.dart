import 'package:material_ui/material_ui.dart';

import '../../data/films.dart';
import '../../ui/glass_menu.dart';
import '../../ui/menu_hold.dart';
import '../held_card.dart';
import '../held_facts.dart';
import '../held_parts.dart';
import '../i18n/language.dart';
import '../portrait_dock.dart';
import 'film_run.dart';
import 'film_seat.dart';
import 'words.dart';

typedef FilmDoors = ({
  VoidCallback resume,
  VoidCallback open,
  VoidCallback page,
  VoidCallback startOver,
  VoidCallback seen,
  VoidCallback? book,
});

typedef FilmOffer = ({String name, IconData mark, VoidCallback run});

String filmLine(ReaderStrings words, VideoCard card) =>
    [?card.within?.short(words), ?card.note(words)].join(' · ');

class FilmBeside implements HeldPlace {
  const FilmBeside();

  @override
  Size get bar => FilmFrame.tall(PortraitDock.seat.height);
  @override
  Rect get card =>
      HeldCardSize.jacket.topLeft & FilmFrame.tall(HeldCardSize.jacket.height);
  @override
  Rect within(Rect slot) => slot;
}

class HeldFilm implements HeldFacts {
  const HeldFilm(
    this.films,
    this.film,
    this.words,
    this.doors, {
    required this.line,
    this.run,
  });
  final Films films;
  final VideoCard film;
  final ReaderStrings words;
  final FilmDoors doors;
  final String line;
  final FilmRun? run;

  @override
  String get title => filmName(words, film);
  @override
  bool get offers => true;
  @override
  HeldPlace get seat => const FilmBeside();
  @override
  Widget cover() => switch (run) {
    final run? => FilmLive(run, film, seat.card.size, held: true),
    null => FilmStill(films, film, seat.card.size),
  };

  FilmOffer get resume => (
    name: run == null ? words.watchResume : words.watchOpenPlayer,
    mark: run == null ? Icons.play_arrow : Icons.movie_outlined,
    run: doors.resume,
  );

  List<FilmOffer> get rest => [
    (
      name: film.within == null ? words.watchGoToFilm : words.watchGoToSeries,
      mark: Icons.info_outline,
      run: doors.page,
    ),
    (name: words.watchStartOver, mark: Icons.replay, run: doors.startOver),
    (name: words.watchMarkWatched, mark: Icons.check, run: doors.seen),
    if (doors.book case final book?)
      (name: words.watchBookInstead, mark: Icons.menu_book_outlined, run: book),
  ];

  Future<void> menu(BuildContext anchor) async {
    final chosen = await showGlassMenu<FilmOffer>(
      anchor,
      dismiss: words.commonClose,
      items: [
        for (final one in [resume, ...rest])
          GlassMenuItem(one, one.name, one.mark),
      ],
    );
    chosen?.run();
  }

  @override
  Widget card(HeldHand hand) => Column(
    mainAxisSize: MainAxisSize.min,
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      HeldArriving(
        hand.shown,
        const Interval(.12, .55),
        from: (at) => hand.settle(at) - Offset(hand.across * (1 - at), 0),
        child: HeldHead(
          title,
          [line],
          spoken: run == null
              ? '${words.watchResumeWhich(title)}, $line'
              : '$title, $line',
          start: seat.card.right + HeldCardSize.beside,
          open: hand.open,
          key: hand.head,
        ),
      ),
      HeldArriving(
        hand.shown,
        const Interval(.2, .7),
        from: hand.settle,
        child: MenuHold(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              const HeldRule(),
              Padding(
                padding: const EdgeInsets.fromLTRB(8, 6, 8, 8),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    HeldLine(resume.name, resume.mark, hand.open),
                    for (final one in rest)
                      HeldLine(one.name, one.mark, () => hand.leave(one.run)),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    ],
  );
}
