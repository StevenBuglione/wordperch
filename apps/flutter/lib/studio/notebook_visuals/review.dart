import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../../reader/i18n/language.dart';
import '../../reader/notebook/visual_words.dart';
import '../../ui/cover_tint.dart';
import '../../ui/glass_surface.dart';
import '../../ui/notebook/visuals/book_map_view.dart';
import '../../ui/notebook/visuals/finished_book_body.dart';
import '../../ui/notebook/visuals/look.dart';
import '../../ui/notebook/visuals/spoken_line.dart';
import '../../ui/press.dart';
import 'ground.dart';
import 'parts.dart';
import 'sample.dart';

typedef SpokenArrival = ({String words, WordsArrival arrival});

enum ReviewPart { whole, tidy, quiet, talk, layout }

class ReviewState extends ChangeNotifier {
  ReviewState({
    required this.book,
    required this.part,
    required this.paper,
    required this.scale,
    required this.still,
    required this.bare,
    this.language = 'en',
  });
  String book;
  ReviewPart part;
  bool paper, still;
  final bool bare;
  final String language;
  double scale;
  final map = BookMapController();
  final scroll = ScrollController();
  final spoken = ValueNotifier<List<SpokenArrival>>(const []);
  final cue = ValueNotifier<({String name, int turn})>((name: '', turn: 0));

  NotebookSample get sample =>
      notebookSamples[book] ?? notebookSamples['novel']!;

  CoverTint get tint {
    Color tuned(HSLColor color, double shift) => color
        .withSaturation(color.saturation.clamp(.34, paper ? .7 : .82))
        .withLightness((paper ? .40 : .60) + shift)
        .toColor();
    return CoverTint(
      tuned(sample.primary, 0),
      tuned(sample.accent, paper ? .04 : .07),
      paper,
    );
  }

  void act(String command) {
    final [name, ...rest] = command.split(':');
    final value = rest.firstOrNull ?? '';
    switch (name) {
      case 'book':
        book = value;
        spoken.value = const [];
        map
          ..chosen = null
          ..chapter = null;
      case 'part':
        part = ReviewPart.values.byName(value);
      case 'theme':
        paper = value == 'paper';
      case 'scale':
        scale = double.parse(value);
      case 'motion':
        still = value == 'reduced';
      case 'chapter':
        return map.turnTo(int.parse(value));
      case 'choose':
        return map.choose(value);
      case 'slow':
        timeDilation = double.parse(value);
        return;
      case 'scroll':
        return scroll.jumpTo(
          double.parse(value).clamp(0, scroll.position.maxScrollExtent),
        );
      default:
        cue.value = (name: command, turn: cue.value.turn + 1);
        return;
    }
    notifyListeners();
  }
}

class ReviewPage extends StatelessWidget {
  const ReviewPage(this.review, {super.key});
  final ReviewState review;

  @override
  Widget build(BuildContext context) {
    final tint = review.tint, sample = review.sample;
    final look = NotebookLook.of(context, tint);
    final copy = ReaderNotebookCopy(context.words);
    return Material(
      color: look.canvas,
      child: Stack(
        fit: StackFit.expand,
        children: [
          SampleGround(look, tint),
          CustomScrollView(
            key: ValueKey((review.book, review.part, review.paper)),
            controller: review.scroll,
            slivers: [
              const SliverToBoxAdapter(child: SizedBox(height: 118)),
              ..._part(context, look, copy, sample, tint),
              const SliverToBoxAdapter(child: SizedBox(height: 150)),
            ],
          ),
          if (review.part == ReviewPart.talk || review.part == ReviewPart.tidy)
            StandInLight(
              review,
              look,
              key: ValueKey((review.book, review.part)),
            ),
          if (!review.bare) _Controls(review, look),
        ],
      ),
    );
  }

  List<Widget> _part(
    BuildContext context,
    NotebookLook look,
    ReaderNotebookCopy copy,
    NotebookSample sample,
    CoverTint tint,
  ) => switch (review.part) {
    ReviewPart.talk => [_boxed(TalkPart(review, look: look, tint: tint))],
    ReviewPart.tidy ||
    ReviewPart.quiet => [_boxed(TidyPart(review, tint: tint, copy: copy))],
    ReviewPart.layout => [
      _boxed(LayoutPart(review, look: look, tint: tint, copy: copy)),
    ],
    ReviewPart.whole => [
      FinishedBookBody(
        book: sample.finished,
        tint: tint,
        copy: copy,
        controller: review.map,
        open: (sources) {},
        openBook: (book) {},
        cover: (context, book) => DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: Alignment.topLeft,
              end: Alignment.bottomRight,
              colors: [look.firstOrb, look.secondOrb],
            ),
          ),
        ),
      ),
    ],
  };
}

Widget _boxed(Widget child) => SliverPadding(
  padding: const EdgeInsets.symmetric(horizontal: NotebookLook.margin),
  sliver: SliverToBoxAdapter(child: child),
);

class _Controls extends StatelessWidget {
  const _Controls(this.review, this.look);
  final ReviewState review;
  final NotebookLook look;

  @override
  Widget build(BuildContext context) {
    void next() {
      final books = notebookSamples.keys.toList();
      final at = (books.indexOf(review.book) + 1) % books.length;
      review.act('book:${books[at]}');
    }

    return MediaQuery.withClampedTextScaling(
      maxScaleFactor: 1.2,
      child: Stack(
        children: [
          Positioned(
            left: 18,
            right: 18,
            top: 60,
            child: Align(
              alignment: AlignmentDirectional.centerStart,
              child: _button(review.sample.title, next),
            ),
          ),
          Positioned(
            left: 18,
            right: 18,
            bottom: 26,
            child: GlassSurface(
              child: Row(
                mainAxisAlignment: MainAxisAlignment.spaceEvenly,
                children: [
                  for (final part in ReviewPart.values)
                    Press(
                      part.name,
                      () => review.act('part:${part.name}'),
                      Padding(
                        padding: const EdgeInsets.all(14),
                        child: Text(
                          part.name,
                          style: look.small.copyWith(
                            color: part == review.part ? look.first : look.ink,
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                      ),
                    ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _button(String label, VoidCallback run) => GlassSurface(
    child: Press(
      label,
      run,
      Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
        child: Text(
          label,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: look.strong.copyWith(fontSize: 15),
        ),
      ),
    ),
  );
}
