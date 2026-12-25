import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/test_me.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/haptics.dart';
import '../../ui/test_me/flight.dart';
import '../i18n/language.dart';
import 'lit_words.dart';
import 'plan.dart';
import 'run.dart';
import 'staged.dart';
import 'verdict.dart';
import 'words.dart';

class OrderScene extends StatefulWidget {
  const OrderScene(this.run, this.reading, {super.key});
  final TestRun run;
  final ScrollController reading;

  @override
  State<OrderScene> createState() => _OrderSceneState();
}

class _OrderSceneState extends State<OrderScene>
    with SingleTickerProviderStateMixin {
  late final enter = AnimationController.unbounded(vsync: this);
  late final TestTurn turn = widget.run.turn;
  TestQuestion get question => turn.question;
  late final nodes = {
    for (final choice in question.choices)
      choice.id: FocusNode(debugLabel: choice.text),
  };
  Timer? _done;
  bool _began = false;

  TestRun get run => widget.run;
  bool get _told => turn.given != null;

  List<String> get _slots => _told
      ? question.answer
      : [
          ...turn.placed,
          for (final choice in question.choices)
            if (!turn.placed.contains(choice.id)) choice.id,
        ];

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_began) return;
    _began = true;
    enter.spring(
      1,
      UiSpring.unfold,
      still: MediaQuery.disableAnimationsOf(context),
    );
  }

  @override
  void dispose() {
    _done?.cancel();
    enter.dispose();
    for (final node in nodes.values) {
      node.dispose();
    }
    super.dispose();
  }

  void _up() {
    if (!widget.reading.hasClients || widget.reading.offset == 0) return;
    final time = motion(context, 380);
    if (time == Duration.zero) return widget.reading.jumpTo(0);
    unawaited(widget.reading.animateTo(0, duration: time, curve: curve));
  }

  void _take(String id) {
    Haptics.selection();
    run.take(id);
    _done?.cancel();
    if (turn.allPlaced) {
      _done = Timer(const Duration(milliseconds: 780), () {
        run.placedAll();
        _up();
        if (turn.right) Haptics.success();
        _done = Timer(
          const Duration(milliseconds: 620),
          () => run.settle(turn),
        );
      });
    } else if (turn.placed.contains(id) && televisionOf(context)) {
      nodes[_slots[turn.placed.length]]!.requestFocus();
    }
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([run, enter]),
    builder: (context, _) {
      final sizes = LineSizes.of(context);
      final safe = MediaQuery.paddingOf(context);
      final size = MediaQuery.sizeOf(context);
      final edge = math.max(sizes.edge, safe.left);
      return Opacity(
        opacity: enter.value.clamp(0, 1),
        child: Padding(
          padding: EdgeInsets.fromLTRB(
            edge,
            safe.top + sizes.head,
            math.max(sizes.edge, safe.right),
            safe.bottom + (_told ? sizes.foot : 0),
          ),
          child: StagedScroll(
            widget.reading,
            children: [
              _heading(context, sizes),
              SizedBox(height: sizes.passage * 1.2),
              _rows(
                context,
                sizes,
                math.min(size.width - edge * 2, sizes.passage * 32),
              ),
            ],
          ),
        ),
      );
    },
  );

  Widget _heading(BuildContext context, LineSizes sizes) {
    final words = context.words, ink = Tones.of(context).ink;
    final title = _told
        ? TestWords(words).verdict(turn)
        : turn.placed.isEmpty
        ? words.testMeFirst
        : words.testMeThen;
    return AnimatedSwitcher(
      duration: motion(context, 260),
      layoutBuilder: (now, before) => Stack(children: [...before, ?now]),
      child: Verdict(
        title,
        key: ValueKey(title),
        also: _told
            ? ''
            : televisionOf(context)
            ? words.testMeFirstRemote
            : words.testMeFirstHow,
        title: type(
          sizes.verdict,
          weight: FontWeight.w700,
          color: ink,
          tracking: sizes.verdict * -.03,
          height: 1.1,
          optical: true,
        ),
        note: type(sizes.also, color: ink, tracking: -.3),
      ),
    );
  }

  Widget _rows(BuildContext context, LineSizes sizes, double width) {
    final slots = _slots, words = TestWords(context.words);
    final number =
        sizes.name * MediaQuery.textScalerOf(context).scale(1).clamp(1, 1.3);
    final column = number * 1.25;
    final eventStyle = _eventStyle(context, sizes);
    final noteStyle = whereStyle(context, sizes);
    final gap = sizes.passage * .95;
    final tops = <String, double>{}, heights = <String, double>{};
    var at = 0.0;
    for (final (i, id) in slots.indexed) {
      final said = _note(words, id, i);
      final high = math.max(
        number * 1.1,
        _tall(context, question.choice(id).text, eventStyle, width - column) +
            (said == null
                ? 0
                : 4 + _tall(context, said, noteStyle, width - column)),
      );
      tops[id] = at;
      heights[id] = high;
      at += high + gap;
    }
    return SizedBox(
      height: at + gap,
      child: Stack(
        clipBehavior: Clip.none,
        children: [
          for (final (i, id) in slots.indexed)
            AnimatedPositioned(
              key: ValueKey(i),
              duration: motion(context, 380),
              curve: curve,
              left: 0,
              top: tops[id],
              child: ExcludeSemantics(child: _number(context, i, number)),
            ),
          for (final choice in question.choices)
            AnimatedPositioned(
              key: ValueKey(choice.id),
              duration: motion(context, 420),
              curve: curve,
              left: column,
              top: tops[choice.id],
              width: width - column,
              height: heights[choice.id],
              child: _event(
                context,
                choice,
                slots.indexOf(choice.id),
                eventStyle,
                noteStyle,
                words,
              ),
            ),
        ],
      ),
    );
  }

  static TextStyle _eventStyle(BuildContext context, LineSizes sizes) => type(
    sizes == LineSizes.couch ? 42 : 22,
    weight: FontWeight.w600,
    color: Tones.of(context).ink,
    tracking: -.5,
    height: 1.24,
    optical: true,
  );

  Widget _number(BuildContext context, int slot, double size) {
    final filled = _told || slot < turn.placed.length;
    return AnimatedOpacity(
      opacity: filled
          ? 1
          : slot == turn.placed.length
          ? .5
          : .16,
      duration: motion(context, 260),
      child: Text(
        '${slot + 1}',
        textScaler: TextScaler.noScaling,
        style: LineFlight.nameStyle(size, Tones.of(context).ink),
      ),
    );
  }

  String? _note(TestWords words, String id, int slot) {
    if (!_told) return null;
    final chapter = question.choice(id).chapter;
    final put = turn.given!.placed.indexOf(id);
    final said = [
      if (chapter != null) words.words.libraryChapter(chapter),
      if (put != slot) words.put(put),
    ];
    return said.isEmpty ? null : said.join(' · ');
  }

  Widget _event(
    BuildContext context,
    TestChoice choice,
    int slot,
    TextStyle style,
    TextStyle noteStyle,
    TestWords words,
  ) {
    final had = turn.placed.contains(choice.id);
    final said = _note(words, choice.id, slot);
    return LitWords(
      had && !_told ? '${slot + 1}, ${choice.text}' : choice.text,
      () => _take(choice.id),
      enabled: !_told,
      node: nodes[choice.id],
      first: slot == 0 && turn.placed.isEmpty,
      builder: (context, {required lit}) => GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: _told || televisionOf(context) ? null : () => _take(choice.id),
        child: AnimatedScale(
          scale: lit ? 1.03 : 1,
          alignment: Alignment.centerLeft,
          duration: motion(context, 260),
          curve: curve,
          child: AnimatedOpacity(
            duration: motion(context, 220),
            opacity: lit || had || _told ? 1 : .7,
            child: Align(
              alignment: AlignmentDirectional.centerStart,
              child: SingleChildScrollView(
                physics: const NeverScrollableScrollPhysics(),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(choice.text, style: style),
                    if (said != null)
                      Padding(
                        padding: const EdgeInsets.only(top: 4),
                        child: Text(said, style: noteStyle),
                      ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  double _tall(
    BuildContext context,
    String words,
    TextStyle style,
    double room,
  ) {
    final painter = TextPainter(
      text: TextSpan(text: words, style: style),
      textDirection: Directionality.of(context),
      textScaler: MediaQuery.textScalerOf(context),
    )..layout(maxWidth: room);
    final tall = painter.height;
    painter.dispose();
    return tall;
  }
}
