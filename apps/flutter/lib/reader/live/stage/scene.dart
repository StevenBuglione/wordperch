import 'dart:math' as math;

import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import '../../../domain/stage_event.dart';
import '../../../kit.dart';
import '../../../ui/a2ui/stage_show.dart';
import '../../../ui/faded_glass.dart';
import '../../../ui/hand_speed.dart';
import '../../../ui/settling_text.dart';
import '../../../ui/stage/anchors.dart';
import '../../../ui/stage/edge_words.dart';
import '../../../ui/stage/look.dart';
import '../../i18n/language.dart';
import '../../thinking/aloud.dart';
import 'change.dart';
import 'copy.dart';
import 'footnote.dart';
import 'run.dart';
import 'turns.dart';
import 'words.dart';

class LiveScene extends StatefulWidget {
  const LiveScene({
    required this.run,
    required this.look,
    required this.captions,
    required this.open,
    required this.book,
    required this.over,
    required this.under,
    this.cover,
    super.key,
  });
  final StageRun run;
  final StageLook look;
  final bool captions;
  final ValueChanged<StageEvent> open;
  final Rect book;
  final double over, under;
  final ImageProvider? cover;

  @override
  State<LiveScene> createState() => _LiveSceneState();
}

class _LiveSceneState extends State<LiveScene>
    with SingleTickerProviderStateMixin {
  late final change = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 950),
  )..addStatusListener(_changed);
  late final carry = CurvedAnimation(parent: change, curve: StageLook.settle);
  final anchors = <StagePicture, StageAnchors>{};
  StagePicture? now, before;
  StageAnchor? from;
  static const _most = .66;
  String? carried;
  bool still = false;

  StageShow get show => widget.run.show;

  @override
  void initState() {
    super.initState();
    now = show.shown;
    change.value = 1;
    widget.run.addListener(_follow);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    still = MediaQuery.disableAnimationsOf(context);
  }

  @override
  void didUpdateWidget(LiveScene old) {
    super.didUpdateWidget(old);
    if (old.run == widget.run) return;
    old.run.removeListener(_follow);
    widget.run.addListener(_follow);
  }

  @override
  void dispose() {
    widget.run.kept = now;
    widget.run.removeListener(_follow);
    carry.dispose();
    change.dispose();
    super.dispose();
  }

  void _follow() {
    final next = show.shown;
    if (next != now) {
      final thing = show.looking == null && !still ? show.carry : null;
      before = still ? null : now;
      from = before == null || thing == null ? null : anchors[before]?[thing];
      carried = from == null ? null : thing;
      now = next;
      anchors.removeWhere((picture, _) => picture != now && picture != before);
      if (still || show.moments.isEmpty && next?.kind == 'Edge') {
        change.value = 1;
        before = null;
      } else {
        change.forward(from: 0).ignore();
      }
    }
    setState(() {});
  }

  void _changed(AnimationStatus status) {
    if (status != AnimationStatus.completed || before == null) return;
    setState(() {
      before = carried = from = null;
    });
  }

  void _swipe(DragEndDetails event) {
    final speed = event.velocity.pixelsPerSecond.dx;
    if (speed.abs() < 260) return;
    _turn(speed > 0 ? -1 : 1);
  }

  bool _turns(int way) {
    final last = show.moments.length;
    final to = (show.looking ?? last) + way;
    return last > 0 && to >= 0 && to <= last;
  }

  void _turn(int way) {
    if (!_turns(way)) return;
    final last = show.moments.length;
    final to = (show.looking ?? last) + way;
    widget.run.look(to >= last ? null : to);
  }

  Widget _picture(StagePicture picture, {required bool leaving}) {
    final faded = Tween<double>(begin: leaving ? 1 : 0, end: leaving ? 0 : 1)
        .animate(
          CurvedAnimation(
            parent: change,
            curve: leaving
                ? const Interval(0, .30, curve: Curves.easeOut)
                : const Interval(.26, .8, curve: Curves.easeOut),
          ),
        );
    return Positioned.fill(
      key: ObjectKey(picture),
      child: IgnorePointer(
        ignoring: leaving,
        child: ExcludeSemantics(
          excluding: leaving,
          child: FadeTransition(
            opacity: faded,
            child: StageScope(
              look: widget.look,
              anchors: anchors.putIfAbsent(picture, StageAnchors.new),
              still: still,
              carried: carried,
              leaving: leaving,
              live: !leaving,
              settled: widget.run.kept == picture,
              asking: widget.run.asking && show.looking == null,
              hearing: widget.run.hearing && show.looking == null,
              reading: leaving ? null : widget.run.reading,
              said: leaving ? null : widget.run.said,
              cover: widget.cover,
              book: show.moments.isEmpty ? widget.book : null,
              asks: widget.run.asks,
              touch: widget.run.touch,
              copy: ReaderStageCopy(context.words),
              child: Semantics(
                container: true,
                explicitChildNodes: true,
                label: picture.event.plain,
                customSemanticsActions: {
                  if (_turns(-1))
                    CustomSemanticsAction(
                      label: context.words.liveEarlier,
                    ): () =>
                        _turn(-1),
                  if (_turns(1))
                    CustomSemanticsAction(label: context.words.liveLater): () =>
                        _turn(1),
                },
                child: StageArea(picture.view),
              ),
            ),
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final run = widget.run;
    final look = widget.look;
    final hearing = run.hearing;
    final picture = now;
    final asked = hearing && show.looking == null;
    final thinking = run.thinking;
    final aside = picture != null && run.watching;
    final alone = picture == null || aside;
    final beside = SpokenThinkingLine.tallAt(context);
    final extra = math.max(0.0, beside - 44);
    return HandDetector(
      excludeFromSemantics: true,
      onHorizontalDragEnd: _swipe,
      child: Stack(
        fit: StackFit.expand,
        children: [
          LayoutBuilder(
            builder: (context, box) => Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Expanded(
                  child: Stack(
                    clipBehavior: Clip.none,
                    fit: StackFit.expand,
                    children: [
                      BesideGlass(
                        Stack(
                          clipBehavior: Clip.none,
                          children: [
                            Positioned.fill(
                              top: -widget.over,
                              bottom: -widget.under - StageFootnote.height,
                              child: IgnorePointer(
                                ignoring: !alone,
                                child: AnimatedOpacity(
                                  opacity: alone ? 1 : 0,
                                  duration: motion(context, 420),
                                  child:
                                      alone ||
                                          before != null ||
                                          thinking != null
                                      ? SpokenWords(
                                          run,
                                          look,
                                          over: widget.over,
                                          under:
                                              widget.under +
                                              StageFootnote.height,
                                          led: alone,
                                        )
                                      : null,
                                ),
                              ),
                            ),
                            Positioned.fill(
                              child: IgnorePointer(
                                ignoring: aside,
                                child: AnimatedOpacity(
                                  opacity: aside
                                      ? 0
                                      : asked
                                      ? .22
                                      : 1,
                                  duration: motion(context, 420),
                                  curve: Curves.easeOut,
                                  child: Stack(
                                    clipBehavior: Clip.none,
                                    children: [
                                      if (before case final old?)
                                        _picture(old, leaving: true),
                                      if (picture != null)
                                        _picture(picture, leaving: false),
                                      if (from case final start?
                                          when carried != null)
                                        Positioned.fill(
                                          child: Carrier(
                                            thing: carried!,
                                            from: start,
                                            to: anchors.putIfAbsent(
                                              picture!,
                                              StageAnchors.new,
                                            ),
                                            progress: carry,
                                            scaler: MediaQuery.textScalerOf(
                                              context,
                                            ),
                                          ),
                                        ),
                                    ],
                                  ),
                                ),
                              ),
                            ),
                            if (picture != null)
                              Positioned(
                                left: StageLook.margin,
                                right: StageLook.margin,
                                bottom: thinking == null ? 12 : 12 + extra,
                                child: IgnorePointer(
                                  child: AnimatedOpacity(
                                    opacity: asked && !aside ? 1 : 0,
                                    duration: motion(context, 320),
                                    child: SettlingText(
                                      run.reader?.text ?? '',
                                      style: look.title().copyWith(
                                        fontSize: 30,
                                        fontWeight: FontWeight.w600,
                                      ),
                                    ),
                                  ),
                                ),
                              ),
                          ],
                        ),
                      ),
                      if (!aside) PictureTurns(turns: _turns, turn: _turn),
                    ],
                  ),
                ),
                AnimatedSize(
                  duration: motion(context, 420),
                  curve: StageLook.settle,
                  alignment: Alignment.topCenter,
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      if (picture != null &&
                          !hearing &&
                          (widget.captions || run.wordsOnly))
                        BesideGlass(RunningCaption(run, look)),
                      if (run.deed?.asks ?? false)
                        DeedChoices(run, look)
                      else if (run.change case final change?)
                        LiveChange(
                          run,
                          look,
                          change,
                          tallest: box.maxHeight * _most,
                          key: ObjectKey(change),
                        )
                      else if (run.asking && show.looking == null)
                        StageChoices(run, look),
                    ],
                  ),
                ),
                if (thinking != null)
                  const SizedBox(height: StageFootnote.height)
                else
                  StageFootnote(run, look, widget.open),
              ],
            ),
          ),
          if (thinking != null && !alone)
            Positioned(
              left: StageLook.margin,
              right: 92,
              bottom: StageFootnote.height - 34,
              child: BesideGlass(
                SpokenThinkingLine(thinking, open: false, toggle: run.watch),
              ),
            ),
        ],
      ),
    );
  }
}
