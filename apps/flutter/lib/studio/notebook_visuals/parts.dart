import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/notebook_visuals/note_sheet.dart';
import '../../domain/notebook_visuals/tidying.dart';
import '../../ui/cover_tint.dart';
import '../../ui/notebook/visuals/copy.dart';
import '../../ui/notebook/visuals/look.dart';
import '../../ui/notebook/visuals/spoken_line.dart';
import '../../ui/notebook/visuals/tidy_stage.dart';
import '../../ui/notebook/visuals/way_body.dart';
import '../../ui/press.dart';
import 'review.dart';
import 'sample_essay.dart';

mixin _Cued<T extends StatefulWidget> on State<T> {
  ReviewState get review;
  void cued(String name);
  int _heard = 0;

  void _hear() {
    final cue = review.cue.value;
    if (cue.turn == _heard) return;
    _heard = cue.turn;
    cued(cue.name);
  }

  @override
  void initState() {
    super.initState();
    _heard = review.cue.value.turn;
    review.cue.addListener(_hear);
  }

  @override
  void dispose() {
    review.cue.removeListener(_hear);
    super.dispose();
  }
}

class StandInLight extends StatefulWidget {
  const StandInLight(this.review, this.look, {super.key});
  final ReviewState review;
  final NotebookLook look;

  static Offset at(BuildContext context) {
    final size = MediaQuery.sizeOf(context);
    return Offset(size.width - 54, size.height - 150);
  }

  @override
  State<StandInLight> createState() => _StandInLightState();
}

class _StandInLightState extends State<StandInLight> with _Cued<StandInLight> {
  int turn = 0;
  bool speaking = true;
  final caption = GlobalKey();

  @override
  ReviewState get review => widget.review;

  @override
  void cued(String name) {
    if (name == 'landed') setState(() => speaking = true);
    if (name != 'say') return;
    final box = caption.currentContext?.findRenderObject();
    final said = review.sample.spoken;
    if (box is! RenderBox || turn >= said.length) return;
    review.spoken.value = [
      ...review.spoken.value,
      (
        words: said[turn].note,
        arrival: WordsArrival(
          said: said[turn].said,
          from: box.localToGlobal(Offset.zero) & box.size,
          style: _style,
          light: StandInLight.at(context),
        ),
      ),
    ];
    setState(() {
      turn++;
      speaking = false;
    });
  }

  TextStyle get _style =>
      widget.look.strong.copyWith(fontSize: 17, height: 1.3);

  @override
  Widget build(BuildContext context) {
    final centre = StandInLight.at(context);
    final said = review.sample.spoken;
    final talking =
        review.part == ReviewPart.talk && speaking && turn < said.length;
    return Stack(
      children: [
        Positioned(
          left: centre.dx - 32,
          top: centre.dy - 32,
          width: 64,
          height: 64,
          child: Press(
            'Play',
            () => review.act(review.part == ReviewPart.talk ? 'say' : 'tidy'),
            DecoratedBox(
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                gradient: RadialGradient(
                  center: const Alignment(-.4, -.5),
                  colors: [widget.look.firstOrb, widget.look.secondOrb],
                ),
              ),
            ),
          ),
        ),
        if (talking)
          Positioned(
            left: 34,
            right: 110,
            bottom: MediaQuery.sizeOf(context).height - centre.dy - 30,
            child: Text(said[turn].said, key: caption, style: _style),
          ),
      ],
    );
  }
}

class TalkPart extends StatelessWidget {
  const TalkPart(
    this.review, {
    required this.look,
    required this.tint,
    super.key,
  });
  final ReviewState review;
  final NotebookLook look;
  final CoverTint tint;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Text(review.sample.sheet.title, style: look.title),
      const SizedBox(height: 14),
      Text(review.sample.sheet.points.first.words, style: look.line),
      ValueListenableBuilder(
        valueListenable: review.spoken,
        builder: (context, lines, _) => Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            for (final (i, line) in lines.indexed)
              Padding(
                padding: const EdgeInsets.only(top: 14),
                child: SpokenLine(
                  line.words,
                  key: ValueKey(i),
                  tint: tint,
                  arrival: line.arrival,
                  onSettled: () => review.act('landed'),
                ),
              ),
          ],
        ),
      ),
      const SizedBox(height: 22),
      Text(review.sample.place, style: look.small),
    ],
  );
}

class TidyPart extends StatefulWidget {
  const TidyPart(
    this.review, {
    required this.tint,
    required this.copy,
    super.key,
  });
  final ReviewState review;
  final CoverTint tint;
  final NotebookCopy copy;

  @override
  State<TidyPart> createState() => _TidyPartState();
}

class _TidyPartState extends State<TidyPart> with _Cued<TidyPart> {
  late bool tidied = review.part == ReviewPart.quiet;
  TidiedState state = TidiedState.done;
  bool finished = false;

  @override
  ReviewState get review => widget.review;

  @override
  void cued(String name) {
    if (name == 'tidy') setState(() => tidied = !tidied);
    if (name == 'undo') _undo();
    if (name == 'reset') {
      setState(() {
        tidied = false;
        finished = false;
      });
    }
  }

  void _undo() => setState(() {
    tidied = false;
    state = TidiedState.undoing;
  });

  @override
  Widget build(BuildContext context) {
    final sample = review.sample;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        TidyStage(
          scraps: sample.scraps,
          notes: sample.tidied,
          tidied: tidied,
          watched: review.part == ReviewPart.tidy,
          tint: widget.tint,
          copy: widget.copy,
          light: StandInLight.at(context),
          openNote: (note) {},
          onSettled: () {
            if (!mounted) return;
            setState(() {
              finished = true;
              state = tidied ? TidiedState.done : TidiedState.putBack;
            });
          },
        ),
        const SizedBox(height: 14),
        if (finished || review.part == ReviewPart.quiet)
          TidiedLine(
            count: countTidied(sample.tidied, sample.scraps.length),
            state: state,
            tint: widget.tint,
            copy: widget.copy,
            undo: _undo,
          ),
      ],
    );
  }
}

class LayoutPart extends StatefulWidget {
  const LayoutPart(
    this.review, {
    required this.look,
    required this.tint,
    required this.copy,
    super.key,
  });
  final ReviewState review;
  final NotebookLook look;
  final CoverTint tint;
  final NotebookCopy copy;

  @override
  State<LayoutPart> createState() => _LayoutPartState();
}

class _LayoutPartState extends State<LayoutPart> with _Cued<LayoutPart> {
  SheetLayout kept = SheetLayout.kept, before = SheetLayout.kept;
  SheetLayout? trying;
  late List<NoteRule> rules = [...review.sample.rules];
  NoteRule? fresh;
  RuleTrial? trial;
  bool looking = false, changed = false;
  int added = 0;

  @override
  ReviewState get review => widget.review;

  @override
  void cued(String name) {
    final next = SheetLayout.values.asNameMap()[name];
    if (next != null) _look(next);
    if (name == 'keep') _keep();
    if (name == 'rule') _add(review.sample.suggestion, only: false);
    if (name == 'unrule' && rules.isNotEmpty) {
      setState(() => rules = rules.skip(1).toList());
    }
  }

  SheetNote get page => review.sample.sheet.tellsLayouts
      ? review.sample.sheet
      : essaySample.sheet;

  void _look(SheetLayout next) => setState(() {
    trying = next;
    changed = false;
  });

  void _keep() => setState(() {
    if (trial == null) {
      before = kept;
      kept = trying ?? kept;
      changed = true;
    }
    trial = fresh = trying = null;
  });

  void _add(String words, {required bool only}) => setState(() {
    fresh = NoteRule(
      'added-${added++}',
      words,
      only: only ? review.sample.title : null,
    );
    rules = [...rules, fresh!];
    changed = false;
  });

  Future<void> _show(NoteRule rule) async {
    setState(() => looking = true);
    await Future<void>.delayed(const Duration(milliseconds: 1600));
    if (!mounted) return;
    final note = page;
    setState(() {
      looking = false;
      trial = RuleTrial(
        rule,
        SheetNote(
          id: '${note.id}-after',
          title: note.title,
          short: note.short,
          points: [
            for (final point in note.points)
              SheetPoint(
                point.id,
                '${point.words.split('. ').first.replaceAll('.', '')}.',
                question: point.question,
                heading: point.heading,
              ),
          ],
        ),
      );
    });
  }

  @override
  Widget build(BuildContext context) => WayBody(
    way: NotesWay(
      kept: kept,
      trying: trying,
      page: page,
      own: identical(page, review.sample.sheet),
      rules: rules,
      fresh: fresh,
      trial: trial,
      looking: looking,
      changed: changed,
    ),
    tint: widget.tint,
    copy: widget.copy,
    book: review.sample.title,
    look: _look,
    keep: _keep,
    leave: () => setState(() => trial = fresh = trying = null),
    undo: () => setState(() {
      kept = before;
      changed = false;
    }),
    show: (rule) => unawaited(_show(rule)),
    add: _add,
    change: (rule, words, {required only}) => setState(
      () => rules = [
        for (final each in rules)
          each.id == rule.id
              ? NoteRule(
                  rule.id,
                  words,
                  only: only ? review.sample.title : null,
                )
              : each,
      ],
    ),
    remove: (rule) => setState(
      () => rules = [
        for (final each in rules)
          if (each.id != rule.id) each,
      ],
    ),
    talk: () {},
  );
}
