import 'package:material_ui/material_ui.dart';

import '../../domain/notebook_visuals/note_sheet.dart';
import '../../domain/notebook_visuals/tidying.dart';
import '../../ui/cover_tint.dart';
import '../../ui/notebook/visuals/copy.dart';
import '../../ui/notebook/visuals/look.dart';
import '../../ui/notebook/visuals/note_sheet_view.dart';
import '../../ui/notebook/visuals/rule_list.dart';
import '../../ui/notebook/visuals/spoken_line.dart';
import '../../ui/notebook/visuals/tidy_stage.dart';
import '../../ui/press.dart';
import 'review.dart';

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
  SheetLayout layout = SheetLayout.kept;
  late List<NoteRule> rules = [...review.sample.rules];
  int added = 0;

  @override
  ReviewState get review => widget.review;

  @override
  void cued(String name) {
    final next = SheetLayout.values.asNameMap()[name];
    if (next != null) setState(() => layout = next);
    if (name == 'rule') _add(review.sample.suggestion);
    if (name == 'unrule' && rules.isNotEmpty) {
      setState(() => rules = rules.skip(1).toList());
    }
  }

  void _add(String words) =>
      setState(() => rules = [...rules, NoteRule('added-${added++}', words)]);

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      SheetLayoutPicker(
        layout: layout,
        choose: (next) => setState(() => layout = next),
        copy: widget.copy,
      ),
      const SizedBox(height: 22),
      NoteSheetView(
        note: review.sample.sheet,
        layout: layout,
        tint: widget.tint,
        copy: widget.copy,
      ),
      const SizedBox(height: 26),
      RuleList(
        rules: rules,
        tint: widget.tint,
        copy: widget.copy,
        add: _add,
        change: (rule, words) => setState(
          () => rules = [
            for (final each in rules)
              each.id == rule.id ? NoteRule(rule.id, words) : each,
          ],
        ),
        remove: (rule) => setState(
          () => rules = [
            for (final each in rules)
              if (each.id != rule.id) each,
          ],
        ),
      ),
    ],
  );
}
